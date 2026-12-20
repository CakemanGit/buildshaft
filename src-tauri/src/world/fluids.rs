use super::chunk::*;
use glam::IVec3 as P;
use std::collections::VecDeque;
impl World {
    pub fn simulate(&mut self, t: u64) -> Vec<P> {
        let mut hiss = Vec::new();
        let mut batch: Vec<_> = self.active.drain().collect();
        batch.sort_unstable_by_key(|p| (p.y, p.x, p.z));
        for (i, p) in batch.into_iter().enumerate() {
            if !self.chunks.contains_key(&key(p)) {
                self.sleep_cell(p);
                continue;
            }
            if i >= 2048 {
                self.active.insert(p);
                continue;
            }
            let val = self.get(p);
            let id = val & 4095;
            let down = p - P::Y;
            let below = self.get(down) & 4095;
            if matches!(id, 7 | 8) && matches!(below, 0 | 20 | 21) && p.y > 0 && self.set(down, val)
            {
                self.set(p, 0);
                continue;
            }
            if !matches!(id, 20 | 21) {
                continue;
            }
            if id == 21
                && DIR
                    .iter()
                    .any(|d| *d != P::NEG_Y && self.get(p + *d) & 4095 == 20)
            {
                self.set(p, if val >> 12 == 0 { 29 } else { 4 });
                hiss.push(p);
                continue;
            }
            let period = if id == 20 { 5 } else { 30 };
            if t % period != 0 {
                self.active.insert(p);
                continue;
            }
            let level = (val >> 12) & 7;
            let max = if id == 20 { 7 } else { 3 };
            if val >> 12 != 0
                && self.get(p + P::Y) & 4095 != id
                && !DIR[2..].iter().any(|d| {
                    let v = self.get(p + *d);
                    v & 4095 == id && (v >> 12 & 7) < level
                })
            {
                self.set(p, 0);
                continue;
            }
            if id == 21 && below == 20 {
                self.set(down, 1);
                hiss.push(down);
                continue;
            }
            if below == 0 && p.y > 0 {
                self.set(down, id | 0x8000);
                continue;
            }
            if below == id && val >> 12 != 0 || level >= max {
                continue;
            }
            let mut choices = Vec::new();
            let mut best = 6;
            for d in &DIR[2..] {
                let q = p + *d;
                let v = self.get(q);
                if v != 0 && !(v & 4095 == id && v >> 12 > level + 1 && v >> 12 < 8) {
                    continue;
                }
                let cost = if id == 20 { self.outlet(q, p) } else { 6 };
                if cost < best {
                    best = cost;
                    choices.clear()
                }
                if cost == best {
                    choices.push(q)
                }
            }
            for q in choices {
                self.set(q, id | ((level + 1) << 12));
            }
        }
        hiss
    }
    fn outlet(&self, start: P, source: P) -> u8 {
        let mut queue = VecDeque::from([(start, 1)]);
        let mut seen = vec![source, start];
        while let Some((p, n)) = queue.pop_front() {
            if self.get(p - P::Y) == 0 {
                return n;
            }
            if n < 5 {
                for d in &DIR[2..] {
                    let q = p + *d;
                    if !seen.contains(&q) && self.get(q) == 0 {
                        seen.push(q);
                        queue.push_back((q, n + 1))
                    }
                }
            }
        }
        6
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Result<World, crate::gameplay::registry::RegistryError> {
        let mut w = World::new(std::sync::Arc::new(crate::gameplay::registry::load()?), 1);
        w.insert((0, 0), Chunk::default());
        Ok(w)
    }
    #[test]
    fn generator_drop() -> Result<(), Box<dyn std::error::Error>> {
        let mut w = setup()?;
        let p = P::new(7, 3, 7);
        for x in -2..=3 {
            for z in -1..=1 {
                w.set(p + P::new(x, -1, z), 1);
                if z != 0 || x == -2 || x == 3 {
                    w.set(p + P::new(x, 0, z), 1);
                }
            }
        }
        w.set(p + P::new(1, -1, 0), 0);
        w.set(p + 2 * P::X, 20);
        w.set(p - P::X, 21);
        for t in 1..=40 {
            w.simulate(t);
        }
        assert_eq!(w.get(p), 4);
        assert_eq!(w.get(p - P::X), 21);
        Ok(())
    }
    #[test]
    fn cooling_sheet() -> Result<(), Box<dyn std::error::Error>> {
        let mut w = setup()?;
        for x in 0..16 {
            for z in 0..16 {
                w.set(P::new(x, 3, z), 0x1015);
                w.set(P::new(x, 4, z), 20);
            }
        }
        let start = std::time::Instant::now();
        let h = w.simulate(1);
        println!("Cooling 256 cells {:?}", start.elapsed());
        assert_eq!(h.len(), 256);
        assert_eq!(w.get(P::new(2, 3, 8)), 4);
        Ok(())
    }
}
#[test]
fn cooling_with_lighting() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(std::sync::Arc::new(crate::gameplay::registry::load()?), 9);
    for x in -1..=1 {
        for z in -1..=1 {
            w.insert((x, z), super::generator::generate(9, (x, z)))
        }
    }
    for x in 0..16 {
        for z in 0..16 {
            w.set(P::new(x, 112, z), 0x1015);
            w.set(P::new(x, 113, z), 20);
        }
    }
    let now = std::time::Instant::now();
    let h = w.simulate(1);
    w.relight();
    println!(
        "cooling + lighting: {:?} for {} cells",
        now.elapsed(),
        h.len()
    );
    assert_eq!(h.len(), 256);
    Ok(())
}
