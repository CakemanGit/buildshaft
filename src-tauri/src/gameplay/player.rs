use super::inventory::Stack;
use crate::world::generator::roll;
use crate::{
    ipc::commands::Game,
    physics::{
        aabb::{intersects, Motion},
        raycast::{cast, walls, Hit},
    },
    world::chunk::*,
};
use glam::{IVec3 as P, Vec3};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
pub struct Player {
    pub movement: Motion,
    pub hp: u8,
    pub mode: String,
    pub target: Option<P>,
    pub progress: f32,
    pub cooldown: u8,
}
impl Default for Player {
    fn default() -> Self {
        Self {
            movement: Motion::default(),
            hp: 20,
            mode: "survival".into(),
            target: None,
            progress: 0.,
            cooldown: 0,
        }
    }
}
#[derive(Serialize, Clone)]
pub struct Effect {
    pub p: Vec3,
    pub sound: String,
    pub id: u16,
    pub walls: u32,
}
impl Game {
    pub fn event(&mut self, p: Vec3, sound: &str, id: u16) {
        if self.events.len() < 128 {
            let count = walls(&self.w, p, self.eye());
            self.events.push(Effect {
                p,
                sound: sound.into(),
                id,
                walls: count,
            })
        }
    }
    pub fn held(&self) -> u16 {
        self.bag.slots[self.input.slot.min(8)].id
    }
    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * self.player.movement.eye()
    }
    pub fn look(&self) -> Vec3 {
        let (sy, cy) = self.input.yaw.to_radians().sin_cos();
        let (sp, cp) = self.input.pitch.to_radians().sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }
    pub fn hit(&self) -> Option<Hit> {
        cast(&self.w, self.eye(), self.look(), self.held() == 1022)
    }
    pub fn damage(&mut self, hp: u8) {
        if self.player.mode == "survival" {
            if hp > 0 {
                let d = self.bag.defense(&self.w.reg).min(20);
                self.player.hp = self
                    .player
                    .hp
                    .saturating_sub(((hp as f32 * (1. - d as f32 * 0.04)).ceil() as u8).max(1));
                for slot in &mut self.bag.slots[36..40] {
                    slot.wear(&self.w.reg)
                }
            }
        }
    }
    pub fn advance(&mut self) {
        if !self
            .w
            .chunks
            .contains_key(&key(self.pos.floor().as_ivec3()))
        {
            return;
        }
        let old = self.player.movement.stride;
        let damage = self.player.movement.advance(
            &self.w,
            &mut self.pos,
            self.input.keys,
            self.input.yaw,
            self.player.mode == "spectator",
        );
        self.damage(damage);
        if (old / 1.2) as i32 != (self.player.movement.stride / 1.2) as i32 {
            self.event(
                self.pos,
                "step",
                self.w.get((self.pos - Vec3::Y * 0.1).floor().as_ivec3()) & 4095,
            )
        }
        if self.pos.y < -8. || self.player.hp == 0 {
            self.pos = Vec3::new(8.5, self.w.surface(8, 8) as f32 + 1., 8.5);
            self.player.hp = 20;
            self.player.movement = Motion::default()
        }
        self.player.cooldown = self.player.cooldown.saturating_sub(1);
        if self.bag.open != 0 {
            self.player.target = None;
            self.player.progress = 0.;
        }

        if self.bag.open != 0 {
            return;
        }
        let slot = self.input.slot.min(8);
        let held = self.held();
        if self.player.cooldown == 0 && self.player.mode != "spectator" {
            if self.input.keys & 512 != 0 && held != 0 {
                let item = self.bag.slots[slot].take(1);
                let dir = self.look();
                let p = self.eye() + dir * 0.7;
                let e = self.spawn(super::entities::Kind::Loot, p);
                e.item = item;
                e.v = dir * 5.;
                self.player.cooldown = 5;
                return;
            }
            if self.input.keys & 128 != 0 && self.attack() {
                return;
            }
            if self.input.keys & 256 != 0 && self.bag.hunger < 20 {
                if let Some(f) = self.w.reg.item(held).and_then(|v| v.food.as_ref()) {
                    self.bag.hunger = (self.bag.hunger + f.hunger).min(20);
                    self.bag.saturation = (self.bag.saturation + f.saturation).min(20.);
                    self.consume();
                    self.player.cooldown = 12;
                    return;
                }
            }
        }
        let Some(h) = self.hit() else {
            self.player.progress = 0.;
            self.player.target = None;
            return;
        };
        let id = self.w.get(h.p) & 4095;
        if self.player.target != Some(h.p) || self.input.keys & 128 == 0 {
            self.player.progress = 0.;
            self.player.target = Some(h.p)
        }
        if self.player.mode == "spectator" || self.player.cooldown > 0 {
            return;
        }
        let held = self.held();
        if self.input.keys & 128 != 0 {
            let b = self.w.reg.block(id);
            if b.hardness < 0. {
                return;
            }
            let tool = self.w.reg.item(held).and_then(|i| i.tool.as_ref());
            let matches = tool.is_some_and(|t| t.kind == b.tool && t.tier >= b.min_tier);
            let duration = if self.player.mode == "creative" {
                0.
            } else if matches || b.tool == "any" || b.tool == "none" {
                b.hardness * 1.5
                    / if matches {
                        tool.map_or(1., |t| t.speed)
                    } else {
                        1.
                    }
            } else {
                b.hardness * 5.
            };
            let harvest = b.min_tier == 0 || matches;
            self.player.progress += 0.05 / duration.max(0.05);
            if self.ticks % 4 == 0 {
                self.event(h.p.as_vec3(), "dig", id)
            }
            if self.player.progress >= 0.99999 {
                self.w.set(h.p, if id == 25 { 20 } else { 0 });
                self.event(h.p.as_vec3() + Vec3::splat(0.5), "break", id);
                self.player.progress = 0.;
                self.player.cooldown = 3;
                self.break_storage(h.p);
                if harvest && self.player.mode != "creative" {
                    let mut drop = Vec::new();
                    for (i, d) in self.w.reg.block(id).drops.iter().enumerate() {
                        let rand = roll(self.w.seed ^ self.ticks ^ (i as u64));
                        if ((rand % 10000) as f32) < d.chance * 10000. {
                            if let Some(v) = self.w.reg.id(&d.item) {
                                if v != 20 {
                                    drop.push(Stack::new(
                                        v,
                                        d.count[0]
                                            + ((rand >> 16) as u16 % (d.count[1] - d.count[0] + 1)),
                                    ))
                                }
                            }
                        }
                    }
                    for item in drop {
                        self.drop_at(h.p.as_vec3() + Vec3::splat(0.5), item)
                    }
                }
                if self.player.mode != "creative" {
                    self.bag.slots[slot].wear(&self.w.reg);
                }
                self.player.target = None;
            }
        } else if self.input.keys & 256 != 0 {
            if self.input.keys & 32 == 0 && self.interact(h.p) {
                self.player.cooldown = 5;
                return;
            }
            if matches!(id, 17..=19) && self.input.keys & 32 == 0 {
                self.open_box(h.p, id);
                self.player.cooldown = 4;
                return;
            }
            let q = h.p + h.n;
            if held == 1022 && matches!(id, 20 | 21) && self.w.get(h.p) >> 12 == 0 {
                self.w.set(h.p, 0);
                self.bag.slots[slot].take(1);
                let rest = self.bag.add(
                    &self.w.reg,
                    Stack::new(if id == 20 { 1023 } else { 1024 }, 1),
                );
                if rest.n > 0 {
                    self.drop_at(self.pos, rest)
                }
                self.player.cooldown = 6;
                return;
            }
            let block = match held {
                1023 => 20,
                1024 => 21,
                1008 => 37,
                _ => held,
            };
            let orient = if matches!(block, 18 | 19) {
                [1, 3, 0, 2][(self.input.yaw / 90.).round().rem_euclid(4.) as usize % 4]
            } else {
                0
            };
            if block > 0
                && block < 1000
                && self.w.get(q) == 0
                && (!self.w.reg.block(block).solid || !intersects(self.pos, 1.8, q))
                && self.w.set(q, block | (orient << 12))
            {
                if matches!(block, 28 | 37 | 38 | 39 | 41 | 42) && !self.circuit.nodes.contains(&q)
                {
                    self.circuit.nodes.push(q)
                }
                if matches!(held, 1023 | 1024) {
                    self.bag.slots[slot] = Stack::new(1022, 1)
                } else {
                    self.consume()
                }
                self.event(q.as_vec3(), "place", block);
                self.player.cooldown = 4
            }
        }
    }
}
