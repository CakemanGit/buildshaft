use super::inventory::Stack;
use crate::{
    ipc::commands::Game,
    physics::{
        aabb::slide,
        raycast::{trace, walls},
    },
    world::{chunk::*, generator::roll},
};
use glam::{IVec3 as P, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Sheep,
    Cow,
    Zombie,
    Archer,
    Ember,
    Loot,
    Arrow,
    Tnt,
}
use Kind::*;
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    Idle,
    Wander,
    Panic,
    Hunt,
    Retreat,
    Shoot,
    Melee,
    Swell,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Entity {
    pub uid: u64,
    pub kind: Kind,
    pub p: Vec3,
    pub v: Vec3,
    pub goal: Goal,
    pub hp: u8,
    pub timer: u16,
    pub cd: u16,
    pub age: u32,
    pub swell: u8,
    pub item: Stack,
    pub dest: Vec3,
    pub next: Vec3,
}
impl Entity {
    pub fn spawn(uid: u64, kind: Kind, p: Vec3) -> Self {
        Self {
            uid,
            kind,
            p,
            v: Vec3::ZERO,
            goal: Goal::Idle,
            hp: if matches!(kind, Cow | Sheep) { 10 } else { 20 },
            timer: 0,
            cd: 0,
            age: 0,
            swell: 0,
            item: Stack::default(),
            dest: p,
            next: p,
        }
    }
    fn peaceful(&self) -> bool {
        matches!(self.kind, Cow | Sheep)
    }
    fn eye(&self) -> Vec3 {
        self.p
            + Vec3::Y
                * match self.kind {
                    Sheep | Cow => 1.,
                    Ember => 0.68,
                    _ => 1.53,
                }
    }
    pub fn goal(&mut self, d: f32, los: bool) -> Goal {
        if self.peaceful() {
            return if self.timer > 0 {
                Goal::Panic
            } else if self.dest.distance(self.p) > 0.9 {
                Goal::Wander
            } else {
                Goal::Idle
            };
        }
        if self.kind == Ember {
            if !los || d > 7. {
                self.swell = 0
            } else if d < 3. || self.swell > 0 {
                self.swell = self.swell.saturating_add(1);
                return Goal::Swell;
            }
        }
        if self.timer == 0 && (d > 16. || !los) {
            return Goal::Idle;
        }
        if self.kind == Archer && los {
            if d < 8. {
                return Goal::Retreat;
            }
            if d <= 12. {
                return Goal::Shoot;
            }
        }
        if self.kind == Zombie && d < 1.7 && los {
            Goal::Melee
        } else {
            Goal::Hunt
        }
    }
}
fn walkable(w: &World, p: P) -> bool {
    let solid = |q| w.reg.block(w.get(q)).solid;
    solid(p - P::Y) && !solid(p) && !solid(p + P::Y) && !matches!(w.get(p) & 4095, 20 | 21)
}
pub fn path(w: &World, start: P, target: P) -> Option<Vec3> {
    let heuristic = |p: P| (p - target).abs().element_sum();
    let mut queue = BinaryHeap::from([Reverse((heuristic(start), 0, start.to_array()))]);
    let mut cost = HashMap::from([(start, (0, start))]);
    let mut best = start;
    for _ in 0..256 {
        let Some(Reverse((_, g, a))) = queue.pop() else {
            break;
        };
        let p = P::from(a);
        if heuristic(p) < heuristic(best) {
            best = p
        }
        if p == target {
            break;
        }
        for d in &DIR[2..] {
            for k in [0, 1, -1, -2] {
                let q = p + *d + P::Y * k;
                if !walkable(w, q) || k == 1 && w.reg.block(w.get(p + P::Y * 2)).solid {
                    continue;
                }
                let n = g + 1 + k.abs();
                if cost.get(&q).is_none_or(|v| v.0 > n) {
                    cost.insert(q, (n, p));
                    queue.push(Reverse((n + heuristic(q), n, q.to_array())));
                }
                break;
            }
        }
    }
    if best == start {
        return None;
    }
    while let Some((_, from)) = cost.get(&best) {
        if *from == start {
            break;
        }
        best = *from;
    }
    Some(best.as_vec3() + Vec3::new(0.5, 0., 0.5))
}
pub fn blast_damage(w: &World, source: Vec3, feet: Vec3, r: f32) -> u8 {
    let amount = (1. - feet.distance(source) / r).max(0.);
    let shield = if walls(w, source, feet + Vec3::Y * 0.18) > 0 {
        0.13
    } else {
        1.
    };
    (22. * amount * shield).round() as u8
}
impl Game {
    pub fn spawn(&mut self, k: Kind, p: Vec3) -> &mut Entity {
        self.next_uid += 1;
        let i = self.entities.len();
        self.entities.push(Entity::spawn(self.next_uid, k, p));
        &mut self.entities[i]
    }
    pub fn drop_at(&mut self, p: Vec3, mut item: Stack) {
        for e in &mut self.entities {
            if e.kind == Loot && e.p.distance(p) < 1.5 {
                e.item.add(&mut item, &self.w.reg, 64);
                if item.n == 0 {
                    return;
                }
            }
        }
        if item.id == 0 || item.n == 0 {
            return;
        }
        let e = self.spawn(Loot, p);
        e.item = item;
        e.v = Vec3::new(0.7, 3., -0.54)
    }
    pub fn explode(&mut self, p: Vec3, r: f32) {
        self.event(p, "boom", 28);
        self.damage(blast_damage(&self.w, p, self.pos, r));
        let center = p.floor().as_ivec3();
        let n = r.ceil() as i32;
        for x in -n..=n {
            for z in -n..=n {
                for y in -n..=n {
                    let q = center + P::new(x, y, z);
                    let id = self.w.get(q) & 4095;
                    if !matches!(id, 0 | 6 | 29) && q.as_vec3().distance(p) < r {
                        self.w.set(q, 0);
                        self.break_storage(q);
                        if id == 28 {
                            let e = self.spawn(Tnt, q.as_vec3() + Vec3::splat(0.5));
                            e.age = 65;
                            e.v.y = 3.
                        }
                    }
                }
            }
        }
    }
    pub fn break_storage(&mut self, p: P) {
        if let Some(i) = self.stores.iter().position(|s| s.p == p) {
            let s = self.stores.swap_remove(i);
            for v in s.slots {
                self.drop_at(p.as_vec3() + Vec3::splat(0.5), v)
            }
        }
    }
    pub fn attack(&mut self) -> bool {
        let o = self.eye();
        let d = self.look();
        let limit = self.hit().map_or(4., |v| v.distance.min(4.));
        let hit = self
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if matches!(e.kind, Loot | Tnt | Arrow) {
                    return None;
                }
                let center = e.p + (e.eye() - e.p) * 0.55;
                let t = (center - o).dot(d);
                let v = (o + d * t - center) * Vec3::new(1., 0.65, 1.);
                (t > 0. && t <= limit && v.length() < 0.61).then_some((i, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = hit else { return false };
        let held = self.held();
        let damage = self
            .w
            .reg
            .item(held)
            .and_then(|i| i.tool.as_ref())
            .map_or(1, |t| t.damage);
        let e = &mut self.entities[i];
        e.hp = e.hp.saturating_sub(damage);
        e.v += d * 4. + Vec3::Y * 3.;
        e.timer = if e.peaceful() { 80 } else { 220 };
        let p = e.p;
        if e.kind == Zombie {
            for z in &mut self.entities {
                if z.kind == Zombie && z.p.distance(p) <= 35. {
                    z.timer = 220
                }
            }
        }
        self.event(p, "hit", 3);
        self.player.cooldown = 8;
        self.bag.slots[self.input.slot.min(8)].wear(&self.w.reg);
        true
    }
    fn populate(&mut self) {
        if self
            .entities
            .iter()
            .filter(|e| !matches!(e.kind, Loot | Arrow | Tnt))
            .count()
            >= 24
        {
            return;
        }
        let s = roll(self.ticks ^ self.w.seed);
        let angle = (s % 628) as f32 * 0.01;
        let friendly = self.entities.iter().filter(|e| e.peaceful()).count() < 6;
        let r = if friendly {
            5. + (s % 11) as f32
        } else {
            24. + (s % 40) as f32
        };
        let mut p = (self.pos + r * Vec3::new(angle.sin(), 0., angle.cos()))
            .floor()
            .as_ivec3();
        if self.session.challenge
            && (key(p).0 - key(self.pos.floor().as_ivec3()).0)
                .abs()
                .max((key(p).1 - key(self.pos.floor().as_ivec3()).1).abs())
                > 2
        {
            return;
        }
        if !self.w.chunks.contains_key(&key(p)) {
            return;
        }
        p.y = self.w.surface(p.x, p.z);
        if !walkable(&self.w, p) {
            return;
        }
        let l = self.w.light(p);
        let k = if friendly {
            if s % 2 == 0 {
                Sheep
            } else {
                Cow
            }
        } else {
            if l & 15 > 7 || l >> 4 > 7 && self.ticks % 24000 < 12000 {
                return;
            }
            [Zombie, Archer, Ember][(s % 3) as usize]
        };
        self.spawn(k, p.as_vec3() + Vec3::new(0.5, 0., 0.5));
    }
    pub fn actors(&mut self) {
        if self.ticks % 40 == 0 {
            self.populate()
        }
        let mut live = std::mem::take(&mut self.entities);
        let eye = self.eye();
        for mut e in live.drain(..) {
            e.age = e.age.saturating_add(1);
            e.cd = e.cd.saturating_sub(1);
            e.timer = e.timer.saturating_sub(1);
            let d = e.p.distance(self.pos);
            if e.p.y < -8. || d > 112. && e.kind != Loot {
                continue;
            }
            if e.kind == Loot || e.kind == Tnt {
                if e.kind == Tnt && e.age >= 80 {
                    self.explode(e.p, 4.);
                    continue;
                }
                if e.kind == Loot {
                    if e.age >= 6000 {
                        continue;
                    }
                    if e.age % 10 == 0 {
                        for prior in &mut self.entities {
                            if prior.kind == Loot && prior.p.distance(e.p) < 1.5 {
                                prior.item.add(&mut e.item, &self.w.reg, 64)
                            }
                        }
                        if e.item.n == 0 {
                            continue;
                        }
                    }
                    if d < 1.8 && e.age > 9 {
                        e.v = (self.pos + Vec3::Y * 0.55 - e.p) * 9.;
                        if d < 1. {
                            e.item = self.bag.add(&self.w.reg, e.item);
                            if e.item.n == 0 {
                                self.event(e.p, "pickup", 0);
                                continue;
                            }
                        }
                    }
                }
                e.v.y -= 1.;
                let collide = slide(&self.w, &mut e.p, e.v * 0.05, Vec3::splat(0.15), false);
                if collide[1] {
                    e.v.y *= -0.3;
                    e.v.x *= 0.7;
                    e.v.z *= 0.7
                }
            } else if e.kind == Arrow {
                let delta = e.v * 0.05;
                e.v.y -= 0.6;
                if e.age > 120
                    || trace(e.p, delta, delta.length(), |p| {
                        if self.w.reg.block(self.w.get(p)).solid {
                            1.
                        } else {
                            0.
                        }
                    })
                    .is_some()
                {
                    continue;
                }
                e.p += delta;
                let rel = e.p - self.pos;
                if rel.x.abs() < 0.43 && rel.z.abs() < 0.43 && (0.0..1.8).contains(&rel.y) {
                    self.damage(3);
                    continue;
                }
            } else {
                let cell = e.p.floor().as_ivec3();
                if e.kind == Zombie
                    && self.ticks % 24000 < 12000
                    && self.w.light(cell) >> 4 >= 12
                    && self.ticks % 20 == 0
                {
                    e.hp = e.hp.saturating_sub(2)
                }
                if e.hp == 0 {
                    self.drop_at(
                        e.p,
                        Stack::new(
                            match e.kind {
                                Cow => 1020,
                                Sheep => 24,
                                Ember => 1014,
                                _ => 1009,
                            },
                            2,
                        ),
                    );
                    continue;
                }
                let los =
                    self.player.mode != "spectator" && d < 36. && walls(&self.w, e.eye(), eye) == 0;
                if los && d < 16. && !e.peaceful() {
                    e.timer = e.timer.max(60)
                }
                if e.peaceful() && e.age % 130 == 1 {
                    let rand = roll(e.uid ^ self.ticks);
                    let a = (rand % 628) as f32 * 0.01;
                    e.dest = e.p + Vec3::new(a.cos(), 0., a.sin()) * (rand % 9) as f32;
                }
                e.goal = e.goal(d, los);
                let mut speed = 0.;
                match e.goal {
                    Goal::Melee => {
                        if e.cd == 0 {
                            self.damage(3);
                            e.cd = 20
                        }
                    }
                    Goal::Shoot => {
                        if e.cd == 0 {
                            let delta = eye - e.eye();
                            let flight = delta.length() / 18.;
                            let arrow = self.spawn(Arrow, e.eye());
                            arrow.v = delta.normalize_or_zero() * 18. + Vec3::Y * (6. * flight);
                            e.cd = 40;
                            self.event(e.p, "shot", 0)
                        }
                    }
                    Goal::Swell => {
                        if e.swell == 1 {
                            self.event(e.p, "hiss", 21)
                        }
                        if e.swell >= 30 {
                            self.explode(e.p + Vec3::Y * 0.2, 3.5);
                            continue;
                        }
                    }
                    Goal::Wander => speed = 1.2,
                    Goal::Retreat | Goal::Panic => {
                        speed = 3.9;
                        e.dest = e.p + (e.p - self.pos).normalize_or_zero() * 6.
                    }
                    Goal::Hunt => {
                        speed = 2.3;
                        e.dest = self.pos
                    }
                    Goal::Idle => {}
                }
                if speed > 0. {
                    if e.age % 10 == 1 || e.next.distance(e.p) < 0.18 {
                        e.next = path(&self.w, cell, e.dest.floor().as_ivec3()).unwrap_or(e.dest)
                    }
                    let nav = e.next - e.p;
                    let vel = Vec3::new(nav.x, 0., nav.z).normalize_or_zero() * speed;
                    e.v.x = vel.x;
                    e.v.z = vel.z;
                    if nav.y > 0.45 && e.v.y.abs() < 0.01 {
                        e.v.y = 9.
                    }
                } else {
                    e.v.x *= 0.55;
                    e.v.z *= 0.55
                }
                e.v.y -= 1.6;
                let size = Vec3::new(
                    0.29,
                    if e.peaceful() || e.kind == Ember {
                        1.
                    } else {
                        1.76
                    },
                    0.29,
                );
                let hit = slide(&self.w, &mut e.p, e.v * 0.05, size, true);
                if hit[1] {
                    e.v.y = 0.
                }
            }
            self.entities.push(e)
        }
    }
}
#[test]
fn fuse_and_sight() {
    let mut e = Entity::spawn(0, Ember, Vec3::ZERO);
    for _ in 0..15 {
        e.goal(2., true);
    }
    assert_eq!(e.swell, 15);
    e.goal(2., false);
    assert_eq!(e.swell, 0);
    e.goal(2., true);
    e.goal(7.1, true);
    assert_eq!(e.swell, 0);
    e.goal(2., true);
    for _ in 1..30 {
        e.goal(6.9, true);
    }
    assert_eq!(e.swell, 30);
}
#[test]
fn cover_and_path() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(std::sync::Arc::new(super::registry::load()?), 0);
    w.insert((0, 0), Chunk::default());
    for x in 0..8 {
        for z in 0..8 {
            w.set(P::new(x, 0, z), 1);
        }
    }
    let a = Vec3::new(1.5, 1.2, 1.5);
    let b = Vec3::new(3.5, 1., 1.5);
    let high = blast_damage(&w, a, b, 3.5);
    w.set(P::new(2, 1, 1), 1);
    assert!(blast_damage(&w, a, b, 3.5) < high);
    assert!(path(&w, P::new(1, 1, 1), P::new(4, 1, 1)).is_some());
    Ok(())
}
#[test]
fn call_for_help_and_loot_expiration() -> Result<(), Box<dyn std::error::Error>> {
    let instance =
        crate::ipc::commands::new_game(std::sync::Arc::new(super::registry::load()?), 23);
    let mut g = instance.lock();
    g.pos = Vec3::new(8.5, 200., 8.5);
    g.input.pitch = -10.;
    for z in [6.5, 41.5, 42.5] {
        g.spawn(Kind::Zombie, Vec3::new(8.5, 200., z));
    }
    assert!(g.attack());
    assert_eq!(g.entities[1].timer, 220);
    assert_eq!(g.entities[2].timer, 0);
    g.entities.clear();
    let p = g.pos;
    g.drop_at(p, Stack::new(5, 54));
    g.drop_at(p, Stack::new(5, 20));
    assert_eq!(g.entities[0].item.n, 64);
    assert_eq!(g.entities[1].item.n, 10);
    g.entities[0].age = 5999;
    g.actors();
    assert_eq!(g.entities.len(), 1);
    Ok(())
}
