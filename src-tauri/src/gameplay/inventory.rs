use super::registry::Registry;
use crate::ipc::commands::Game;
use glam::IVec3 as P;
use serde::{Deserialize, Serialize};
#[derive(Default, Clone, Copy, Deserialize, Serialize, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: u16,
    pub n: u16,
    pub used: u16,
}
impl Stack {
    pub fn new(id: u16, n: u16) -> Self {
        Self { id, n, used: 0 }
    }
    pub fn take(&mut self, n: u16) -> Stack {
        let k = self.n.min(n);
        let out = Stack { n: k, ..*self };
        self.n -= k;
        if self.n == 0 {
            *self = Self::default()
        }
        out
    }
    pub fn add(&mut self, src: &mut Stack, r: &Registry, limit: u16) {
        if src.n == 0 || self.n > 0 && (self.id != src.id || self.used != src.used) {
            return;
        }
        let cap = r.item(src.id).map_or(64, |i| i.stack);
        let item = src.take(limit.min(cap.saturating_sub(self.n)));
        if item.n > 0 {
            *self = Stack {
                n: self.n + item.n,
                ..item
            }
        }
    }
    pub fn wear(&mut self, r: &Registry) {
        if let Some(max) = r.item(self.id).and_then(|i| {
            i.tool
                .as_ref()
                .map(|t| t.durability)
                .or_else(|| i.armor.as_ref().map(|a| a.durability))
        }) {
            self.used += 1;
            if self.used >= max {
                self.take(1);
            }
        }
    }
}
pub fn insert(r: &Registry, slots: &mut [Stack], mut item: Stack) -> Stack {
    for empty in [false, true] {
        for slot in slots.iter_mut() {
            if empty == (slot.n == 0) {
                slot.add(&mut item, r, 64);
                if item.n == 0 {
                    return item;
                }
            }
        }
    }
    item
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Storage {
    pub p: P,
    pub kind: u16,
    pub slots: Vec<Stack>,
    pub fire: u32,
    pub cook: u32,
    pub fuel: u32,
    pub last: u16,
}
impl Storage {
    pub fn new(p: P, kind: u16) -> Self {
        Self {
            p,
            kind,
            slots: vec![Stack::default(); if kind == 19 { 27 } else { 3 }],
            fire: 0,
            cook: 0,
            fuel: 0,
            last: 0,
        }
    }
    pub fn tick(&mut self, r: &Registry) {
        if self.kind != 18 {
            return;
        }
        self.fire = self.fire.saturating_sub(1);
        if self.last != self.slots[0].id {
            self.last = self.slots[0].id;
            self.cook = 0
        }
        let Some(recipe) = r
            .smelting_recipes
            .iter()
            .find(|s| s.input == r.key(self.last))
        else {
            return;
        };
        let Some(output) = r.id(&recipe.output) else {
            return;
        };
        if self.slots[2].n >= 64 || self.slots[2].id != 0 && self.slots[2].id != output {
            return;
        }
        if self.fire == 0 {
            let f = self.slots[1].id;
            self.fuel = r.item(f).map_or(r.block(f).fuel_ticks, |i| i.fuel_ticks);
            if self.fuel > 0 {
                self.fire = self.fuel;
                self.slots[1].take(1);
                if f == 1024 {
                    self.slots[1] = Stack::new(1022, 1)
                }
            }
        }
        if self.fire == 0 {
            self.cook = self.cook.saturating_sub(2);
            return;
        }
        self.cook += 1;
        if self.cook >= recipe.cook_ticks {
            self.cook = 0;
            self.slots[0].take(1);
            self.slots[2] = Stack::new(output, self.slots[2].n + 1)
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Bag {
    pub slots: Vec<Stack>,
    pub hand: Stack,
    pub open: u16,
    pub location: P,
    pub hunger: u8,
    pub saturation: f32,
}
impl Default for Bag {
    fn default() -> Self {
        let mut slots = vec![Stack::default(); 49];
        for (i, (id, n)) in [
            (1105, 1),
            (1106, 1),
            (1107, 1),
            (5, 32),
            (22, 16),
            (17, 1),
            (18, 1),
            (19, 1),
            (1018, 6),
            (1002, 8),
            (1003, 4),
            (1023, 1),
            (1024, 1),
            (4, 24),
            (40, 12),
            (1108, 1),
        ]
        .into_iter()
        .enumerate()
        {
            slots[i] = Stack::new(id, n)
        }
        Self {
            slots,
            hand: Stack::default(),
            open: 0,
            location: P::ZERO,
            hunger: 20,
            saturation: 5.,
        }
    }
}
impl Bag {
    pub fn defense(&self, r: &Registry) -> u8 {
        self.slots[36..40]
            .iter()
            .filter_map(|v| r.item(v.id)?.armor.as_ref().map(|a| a.defense))
            .sum()
    }
    pub fn add(&mut self, r: &Registry, v: Stack) -> Stack {
        insert(r, &mut self.slots[..36], v)
    }
    pub fn recipe(&self, r: &Registry) -> Stack {
        let w = if self.open == 17 { 3 } else { 2 };
        if !matches!(self.open, 1 | 17) {
            return Stack::default();
        }
        let grid = &self.slots[40..40 + w * w];
        let used: Vec<_> = grid
            .iter()
            .enumerate()
            .filter(|(_, v)| v.n > 0)
            .map(|(i, v)| (i % w, i / w, r.key(v.id)))
            .collect();
        let Some(left) = used.iter().map(|v| v.0).min() else {
            return Stack::default();
        };
        let top = used.iter().map(|v| v.1).min().unwrap_or(0);
        let matches = |k: &str, s: &str| {
            k == s
                || k.strip_prefix('#')
                    .and_then(|tag| r.tags.get(tag))
                    .is_some_and(|items| items.iter().any(|x| x == s))
        };
        for recipe in &r.crafting_recipes {
            let ok = if recipe.pattern.is_empty() {
                let mut parts = recipe.ingredients.clone();
                used.iter().all(|(_, _, s)| {
                    if let Some(i) = parts.iter().position(|k| matches(k, s)) {
                        parts.remove(i);
                        true
                    } else {
                        false
                    }
                }) && parts.is_empty()
            } else {
                let width = recipe.pattern[0].len();
                recipe
                    .pattern
                    .iter()
                    .flat_map(|v| v.chars())
                    .filter(|c| *c != ' ')
                    .count()
                    == used.len()
                    && [false, true].into_iter().any(|mirror| {
                        used.iter().all(|(x, y, s)| {
                            let dx = x - left;
                            if dx >= width {
                                return false;
                            }
                            recipe
                                .pattern
                                .get(y - top)
                                .and_then(|v| {
                                    v.chars().nth(if mirror { width - 1 - dx } else { dx })
                                })
                                .and_then(|c| recipe.key.get(&c))
                                .is_some_and(|k| matches(k, s))
                        })
                    })
            };
            if ok {
                if let Some(id) = r.id(&recipe.result.item) {
                    return Stack::new(id, recipe.result.count);
                }
            }
        }
        Stack::default()
    }
    pub fn click(
        &mut self,
        r: &Registry,
        box_ref: Option<&mut Storage>,
        i: usize,
        right: bool,
        shift: bool,
    ) {
        if self.open == 0 {
            return;
        }
        if i == 49 {
            for _ in 0..if shift { 64 } else { 1 } {
                let mut out = self.recipe(r);
                if out.n == 0 {
                    break;
                }
                if shift {
                    let mut next = self.clone();
                    if next.add(r, out).n > 0 {
                        break;
                    }
                    *self = next
                } else {
                    let mut hand = self.hand;
                    hand.add(&mut out, r, 64);
                    if out.n > 0 {
                        break;
                    }
                    self.hand = hand
                }
                for v in &mut self.slots[40..if self.open == 17 { 49 } else { 44 }] {
                    v.take(1);
                }
            }
            return;
        }
        if (40..49).contains(&i) && !(self.open == 17 || self.open == 1 && i < 44) {
            return;
        }
        let mut v = if i < 49 {
            self.slots[i]
        } else if let Some(s) = box_ref.as_ref().and_then(|b| b.slots.get(i - 50)) {
            *s
        } else {
            return;
        };
        let furnace = self.open == 18;
        if shift {
            if i >= 36 {
                v = self.add(r, v)
            } else if let Some(b) = box_ref {
                if furnace {
                    let n = usize::from(!r.smelting_recipes.iter().any(|s| s.input == r.key(v.id)));
                    b.slots[n].add(&mut v, r, 64)
                } else {
                    v = insert(r, &mut b.slots, v)
                }
                self.slots[i] = v;
                return;
            } else if let Some(n) = armor_slot(r, v.id) {
                self.slots[n].add(&mut v, r, 1)
            } else {
                v = insert(
                    r,
                    if i < 9 {
                        &mut self.slots[9..36]
                    } else {
                        &mut self.slots[..9]
                    },
                    v,
                )
            }
        } else if self.hand.n == 0 {
            self.hand = v.take(if right { v.n.div_ceil(2) } else { v.n })
        } else if i == 52 && furnace {
            self.hand.add(&mut v, r, 64)
        } else if !(36..40).contains(&i) || armor_slot(r, self.hand.id) == Some(i) {
            if self.hand.id != v.id && v.n > 0 {
                std::mem::swap(&mut self.hand, &mut v)
            } else {
                v.add(&mut self.hand, r, if right { 1 } else { 64 })
            }
        }
        if i < 49 {
            self.slots[i] = v
        } else if let Some(b) = box_ref {
            b.slots[i - 50] = v
        }
    }
}
fn armor_slot(r: &Registry, id: u16) -> Option<usize> {
    match r.item(id)?.armor.as_ref()?.slot.as_str() {
        "head" => Some(36),
        "chest" => Some(37),
        "legs" => Some(38),
        "feet" => Some(39),
        _ => None,
    }
}
impl Game {
    pub fn open_box(&mut self, p: P, id: u16) {
        self.bag.open = id;
        self.bag.location = p;
        if matches!(id, 18 | 19) && !self.stores.iter().any(|s| s.p == p) {
            self.stores.push(Storage::new(p, id))
        }
    }
    pub fn slot_action(&mut self, i: usize, right: bool, shift: bool) {
        let storage = self
            .stores
            .iter_mut()
            .find(|s| s.p == self.bag.location && s.kind == self.bag.open);
        self.bag.click(&self.w.reg, storage, i, right, shift);
    }
    pub fn consume(&mut self) {
        if self.player.mode != "creative" {
            self.bag.slots[self.input.slot.min(8)].take(1);
        }
    }
    pub fn close_box(&mut self) {
        for i in 40..=49 {
            let item = if i == 49 {
                std::mem::take(&mut self.bag.hand)
            } else {
                std::mem::take(&mut self.bag.slots[i])
            };
            let rest = self.bag.add(&self.w.reg, item);
            if rest.n > 0 {
                self.drop_at(self.pos, rest)
            }
        }
        self.bag.open = 0;
    }
    pub fn survival(&mut self) {
        for s in &mut self.stores {
            if s.kind == 18 {
                let prev = s.fire > 0;
                s.tick(&self.w.reg);
                if prev != (s.fire > 0) {
                    let state = self.w.get(s.p) & 0x3fff;
                    if state & 4095 == 18 {
                        self.w.set(s.p, state | if s.fire > 0 { 0x4000 } else { 0 });
                    }
                }
            }
        }
        if self.player.mode != "survival" {
            return;
        }
        if self.ticks % 160 == 0 && self.input.keys & 15 != 0 {
            if self.bag.saturation > 0. {
                self.bag.saturation -= 1.
            } else {
                self.bag.hunger = self.bag.hunger.saturating_sub(1)
            }
        }
        if self.ticks % 80 == 0 {
            if self.bag.hunger >= 18 && self.player.hp < 20 {
                self.player.hp += 1;
                self.bag.hunger -= 1
            }
            if self.bag.hunger == 0 {
                self.damage(1)
            }
        }
        if self.ticks % 10 == 0 {
            match self.w.get(self.pos.floor().as_ivec3()) & 4095 {
                21 => self.damage(4),
                35 => self.damage(1),
                _ => {}
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn craft_and_split() -> Result<(), Box<dyn std::error::Error>> {
        let r = super::super::registry::load()?;
        let mut b = Bag {
            open: 1,
            ..Default::default()
        };
        b.slots[40] = Stack::new(9, 1);
        b.click(&r, None, 49, false, false);
        assert_eq!(b.hand, Stack::new(5, 4));
        b.click(&r, None, 40, true, false);
        b.click(&r, None, 42, true, false);
        assert_eq!(b.recipe(&r), Stack::new(1001, 4));
        Ok(())
    }
    #[test]
    fn smelt() -> Result<(), Box<dyn std::error::Error>> {
        let r = super::super::registry::load()?;
        let mut s = Storage::new(P::ZERO, 18);
        s.slots[0] = Stack::new(1003, 2);
        s.slots[1] = Stack::new(1002, 1);
        for _ in 0..199 {
            s.tick(&r)
        }
        assert_eq!(s.slots[2].n, 0);
        s.tick(&r);
        assert_eq!(s.slots[2].id, 1004);
        assert_eq!(s.fire, 1401);
        Ok(())
    }
}
#[test]
fn inventory_close_and_shift_transfer() -> Result<(), Box<dyn std::error::Error>> {
    let game = crate::ipc::commands::new_game(std::sync::Arc::new(super::registry::load()?), 91);
    let mut g = game.lock();
    let origin = P::new(0, 1, 0);
    g.open_box(origin, 19);
    g.slot_action(3, false, true);
    assert_eq!(g.stores[0].slots[0], Stack::new(5, 32));
    assert_eq!(g.bag.slots[3].n, 0);
    g.slot_action(50, true, false);
    assert_eq!(g.bag.hand.n, 16);
    g.close_box();
    assert_eq!(g.bag.slots[3], Stack::new(5, 16));
    assert_eq!(g.bag.open, 0);
    g.open_box(P::new(1, 0, 1), 17);
    for i in [40, 41, 42, 43, 45, 46, 47, 48] {
        g.bag.slots[i] = Stack::new(4, 1)
    }
    g.slot_action(49, false, false);
    assert_eq!(g.bag.hand, Stack::new(18, 1));
    Ok(())
}
#[test]
fn all_patterns_resolve() -> Result<(), Box<dyn std::error::Error>> {
    let r = super::registry::load()?;
    for recipe in &r.crafting_recipes {
        let mut b = Bag {
            open: 17,
            ..Default::default()
        };
        let part = |k: &str| -> Result<Stack, &'static str> {
            let key = k
                .strip_prefix('#')
                .and_then(|tag| r.tags.get(tag)?.first())
                .map_or(k, String::as_str);
            Ok(Stack::new(r.id(key).ok_or("item")?, 1))
        };
        for (i, k) in recipe.ingredients.iter().enumerate() {
            b.slots[40 + i] = part(k)?;
        }
        for (j, row) in recipe.pattern.iter().enumerate() {
            for (i, c) in row.chars().enumerate() {
                if let Some(key) = recipe.key.get(&c) {
                    b.slots[40 + j * 3 + i] = part(key)?
                }
            }
        }
        let result = b.recipe(&r);
        assert_eq!(r.key(result.id), recipe.result.item);
        assert_eq!(result.n, recipe.result.count);
    }
    Ok(())
}
