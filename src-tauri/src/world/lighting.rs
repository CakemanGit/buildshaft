use super::chunk::*;
use crate::gameplay::registry::Registry;
use glam::IVec3 as P;
use std::collections::VecDeque;
fn glow(r: &Registry, v: u16) -> u8 {
    match (v & 4095, v >> 12) {
        (39, 1..) => 15,
        (18, 4..) => 13,
        _ => r.block(v).light,
    }
}
pub fn rebuild(c: &mut Chunk, r: &Registry) {
    let mut queue = VecDeque::new();
    for i in 0..256 {
        let mut sky = 15u8;
        for y in (0..256).rev() {
            let j = i + y * 256;
            let v = c.cells[j];
            let src = glow(r, v);
            sky = sky.saturating_sub(r.block(v).opacity);
            c.light[j] = (sky << 4) | src;
            if src > 0 {
                queue.push_back(j)
            }
        }
    }
    for j in 0..SIZE {
        if c.light[j] < 32 {
            continue;
        }
        if (j & 15 > 0 && c.light[j - 1] >> 4 < (c.light[j] >> 4) - 1)
            || (j & 15 < 15 && c.light[j + 1] >> 4 < (c.light[j] >> 4) - 1)
            || (j & 240 > 0 && c.light[j - 16] >> 4 < (c.light[j] >> 4) - 1)
            || (j & 240 < 240 && c.light[j + 16] >> 4 < (c.light[j] >> 4) - 1)
        {
            queue.push_back(j)
        }
    }
    while let Some(j) = queue.pop_front() {
        let p = P::new((j & 15) as i32, (j >> 8) as i32, ((j >> 4) & 15) as i32);
        for d in DIR {
            let q = p + d;
            if key(q) != (0, 0) || !(0..256).contains(&q.y) {
                continue;
            }
            let k = idx(q);
            let a = r.block(c.cells[k]).opacity.max(1);
            let n = spread(c.light[j], c.light[k], a);
            if n != c.light[k] {
                c.light[k] = n;
                queue.push_back(k)
            }
        }
    }
}
fn spread(from: u8, to: u8, a: u8) -> u8 {
    ((to >> 4).max((from >> 4).saturating_sub(a)) << 4)
        | ((to & 15).max((from & 15).saturating_sub(a)))
}
impl World {
    pub fn light(&self, p: P) -> u8 {
        if !(0..256).contains(&p.y) {
            return 240;
        }
        self.chunks
            .get(&key(p))
            .map_or(0, |c| c.read().light[idx(p)])
    }
    pub fn relight(&mut self) {
        if self.lighting.is_empty() {
            return;
        }
        let mut todo = std::collections::HashSet::new();
        for (x, z) in self.lighting.drain() {
            for i in x - 1..=x + 1 {
                for j in z - 1..=z + 1 {
                    if self.chunks.contains_key(&(i, j)) {
                        todo.insert((i, j));
                    }
                }
            }
        }
        use rayon::prelude::*;
        let mut changed: Vec<_> = todo.iter().copied().collect();
        changed.sort_unstable();
        let chunks = &self.chunks;
        let reg = &self.reg;
        changed.par_iter().for_each(|k| {
            if let Some(c) = chunks.get(k) {
                rebuild(&mut c.write(), reg)
            }
        });
        self.updates.extend(changed.iter().copied());
        let mut queue = VecDeque::new();
        for &(x, z) in &changed {
            let Some(own) = self.chunks.get(&(x, z)) else {
                continue;
            };
            let local = own.value().clone();
            drop(own);
            let local = local.read();
            for d in &DIR[2..] {
                let Some(other) = self.chunks.get(&(x + d.x, z + d.z)) else {
                    continue;
                };
                let adjacent = other.read();
                for i in 0..16 {
                    let p = P::new(
                        x * 16 + if d.x == 0 { i } else { d.x.max(0) * 15 },
                        0,
                        z * 16 + if d.z == 0 { i } else { d.z.max(0) * 15 },
                    );
                    let q = p + *d;
                    let a = idx(p);
                    let b = idx(q);
                    for y in 0..256 {
                        let old = local.light[a + y * 256];
                        let from = adjacent.light[b + y * 256];
                        if old != from
                            && spread(from, old, 1) != old
                            && reg.block(local.cells[a + y * 256]).opacity < 15
                        {
                            queue.push_back(q + P::Y * y as i32);
                        }
                    }
                }
            }
        }
        while let Some(p) = queue.pop_front() {
            let val = self.light(p);
            for d in DIR {
                let q = p + d;
                if !todo.contains(&key(q)) || !(0..256).contains(&q.y) {
                    continue;
                }
                if let Some(c) = self.chunks.get(&key(q)) {
                    let mut c = c.write();
                    let k = idx(q);
                    let old = c.light[k];
                    let new = spread(val, old, self.reg.block(c.cells[k]).opacity.max(1));
                    if new != old {
                        c.light[k] = new;
                        queue.push_back(q)
                    }
                }
            }
        }
    }
}
#[test]
fn across_border() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(std::sync::Arc::new(crate::gameplay::registry::load()?), 1);
    for x in 0..2 {
        w.insert((x, 0), Chunk::default())
    }
    let p = P::new(15, 20, 4);
    w.set(p, 22);
    w.relight();
    assert_eq!(w.light(p + P::X) & 15, 13);
    w.set(p, 0);
    w.relight();
    assert_eq!(w.light(p + P::X) & 15, 0);
    Ok(())
}
