use super::entities::Kind;
use crate::{ipc::commands::Game, world::chunk::DIR};
use glam::{IVec3 as P, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Circuit {
    pub nodes: Vec<P>,
    pub buttons: Vec<(P, u8)>,
}
impl Game {
    pub fn interact(&mut self, p: P) -> bool {
        let v = self.w.get(p);
        match v & 4095 {
            38 => {
                self.w.set(p, v ^ 4096);
            }
            41 => {
                self.w.set(p, 41 | 4096);
                self.circuit.buttons.retain(|(q, _)| *q != p);
                self.circuit.buttons.push((p, 20))
            }
            28 => self.ignite(p),
            _ => return false,
        }
        self.event(p.as_vec3(), "place", 38);
        true
    }
    pub fn ignite(&mut self, p: P) {
        self.w.set(p, 0);
        let e = self.spawn(Kind::Tnt, p.as_vec3() + Vec3::new(0.5, 0., 0.5));
        e.v.y = 4.;
        self.event(p.as_vec3(), "hiss", 28)
    }
    pub fn signal(&mut self) {
        if self.circuit.nodes.is_empty() {
            return;
        }
        for (p, remaining) in &mut self.circuit.buttons {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 && self.w.get(*p) & 4095 == 41 {
                self.w.set(*p, 41);
            }
        }
        self.circuit.buttons.retain(|v| v.1 > 0);
        let mut queue = VecDeque::new();
        let mut power = HashMap::new();
        let mut active = Vec::new();
        for p in &self.circuit.nodes {
            if !self.w.chunks.contains_key(&crate::world::chunk::key(*p)) {
                continue;
            }
            let v = self.w.get(*p);
            let kind = v & 4095;
            if kind == 42 {
                let pressed = self.pos.floor().as_ivec3() == *p
                    || self.entities.iter().any(|e| e.p.floor().as_ivec3() == *p);
                self.w.set(*p, 42 | if pressed { 4096 } else { 0 });
            }
            if matches!(kind, 38 | 41 | 42) && self.w.get(*p) >> 12 != 0 {
                queue.push_back((*p, 16u16))
            }
            if matches!(kind, 28 | 37 | 39) {
                active.push((*p, kind))
            }
        }
        while let Some((p, val)) = queue.pop_front() {
            if val <= 1 {
                continue;
            }
            for d in DIR {
                let q = p + d;
                let id = self.w.get(q) & 4095;
                if matches!(id, 28 | 37 | 39) && power.get(&q).copied().unwrap_or(0) < val - 1 {
                    power.insert(q, val - 1);
                    if id == 37 {
                        queue.push_back((q, val - 1))
                    }
                }
            }
        }
        for (p, id) in active {
            let v = power.get(&p).copied().unwrap_or(0);
            if id == 28 {
                if v > 0 {
                    self.ignite(p)
                }
            } else {
                self.w.set(p, id | (v << 12));
            }
        }
        self.circuit.nodes.retain(|p| {
            !self.w.chunks.contains_key(&crate::world::chunk::key(*p))
                || matches!(self.w.get(*p) & 4095, 28 | 37 | 38 | 39 | 41 | 42)
        })
    }
}
#[test]
fn lever_signal() -> Result<(), Box<dyn std::error::Error>> {
    let game = crate::ipc::commands::new_game(std::sync::Arc::new(super::registry::load()?), 7);
    let mut g = game.lock();
    let p = P::new(2, 123, 4);
    for (i, id) in [38, 37, 37, 39, 28].iter().enumerate() {
        let a = p + P::X * i as i32;
        g.w.set(a, *id);
        g.circuit.nodes.push(a)
    }
    g.interact(p);
    g.signal();
    assert_eq!(g.w.get(p + P::X) >> 12, 15);
    assert_eq!(g.w.get(p + 3 * P::X) >> 12, 13);
    g.interact(p);
    g.signal();
    assert_eq!(g.w.get(p + 3 * P::X), 39);
    Ok(())
}
