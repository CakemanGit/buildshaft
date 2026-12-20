use crate::gameplay::registry::Registry;
use dashmap::DashMap;
use glam::IVec3 as P;
use parking_lot::RwLock;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};
pub type Key = (i32, i32);
pub const SIZE: usize = 65536;
pub const DIR: [P; 6] = [P::Y, P::NEG_Y, P::X, P::NEG_X, P::Z, P::NEG_Z];
pub fn key(p: P) -> Key {
    (p.x >> 4, p.z >> 4)
}
pub fn idx(p: P) -> usize {
    ((p.y << 8) | ((p.z & 15) << 4) | (p.x & 15)) as usize
}
#[derive(Clone)]
pub struct Chunk {
    pub cells: Box<[u16; SIZE]>,
    pub light: Box<[u8; SIZE]>,
    pub biome: [u8; 256],
    pub dirty: bool,
}
impl Default for Chunk {
    fn default() -> Self {
        Self {
            cells: Box::new([0; SIZE]),
            light: Box::new([0; SIZE]),
            biome: [1; 256],
            dirty: false,
        }
    }
}
pub struct World {
    pub reg: Arc<Registry>,
    pub seed: u64,
    pub chunks: DashMap<Key, Arc<RwLock<Chunk>>>,
    pub updates: HashSet<Key>,
    pub pending: HashSet<Key>,
    pub radius: i32,
    pub lighting: HashSet<Key>,
    pub active: HashSet<P>,
    sleeping: HashMap<Key, Vec<P>>,
    cold: VecDeque<(Key, Chunk)>,
}
impl World {
    pub fn new(reg: Arc<Registry>, seed: u64) -> Self {
        Self {
            reg,
            seed,
            chunks: DashMap::new(),
            updates: HashSet::new(),
            pending: HashSet::new(),
            radius: 12,
            lighting: HashSet::new(),
            active: HashSet::new(),
            cold: VecDeque::new(),
            sleeping: HashMap::new(),
        }
    }
    pub fn clear_cache(&mut self) {
        self.cold.clear();
        self.sleeping.clear();
        self.active.clear();
    }
    pub fn scheduled(&self) -> Vec<P> {
        self.active
            .iter()
            .chain(self.sleeping.values().flatten())
            .copied()
            .collect()
    }
    pub fn sleep_cell(&mut self, p: P) {
        self.sleeping.entry(key(p)).or_default().push(p)
    }
    // Detach inactive chunks from the shared map. A hit moves the chunk to the
    // active set and a later eviction makes it the most recently used entry.
    pub fn retire(&mut self, k: Key) {
        if let Some((_, chunk)) = self.chunks.remove(&k) {
            let detached = match Arc::try_unwrap(chunk) {
                Ok(c) => c.into_inner(),
                Err(shared) => shared.read().clone(),
            };
            if self.cold.len() >= 24 {
                self.cold.pop_front();
            }
            self.cold.push_back((k, detached));
        }
    }
    pub fn restore(&mut self, k: Key) -> bool {
        let Some(index) = self.cold.iter().position(|(a, _)| *a == k) else {
            return false;
        };
        let Some((_, c)) = self.cold.remove(index) else {
            return false;
        };
        self.insert(k, c);
        self.lighting.insert(k);
        true
    }
    pub fn insert(&mut self, k: Key, c: Chunk) {
        if let Some(points) = self.sleeping.remove(&k) {
            self.active.extend(points);
        }
        self.cold.retain(|(old, _)| *old != k);
        self.chunks.insert(k, Arc::new(RwLock::new(c)));
        self.invalidate(k)
    }
    pub fn invalidate(&mut self, k: Key) {
        for x in k.0 - 1..=k.0 + 1 {
            for z in k.1 - 1..=k.1 + 1 {
                if self.chunks.contains_key(&(x, z)) {
                    self.updates.insert((x, z));
                }
            }
        }
    }
    pub fn get(&self, p: P) -> u16 {
        if !(0..256).contains(&p.y) {
            return 0;
        }
        self.chunks
            .get(&key(p))
            .map_or(0, |c| c.read().cells[idx(p)])
    }
    pub fn set(&mut self, p: P, v: u16) -> bool {
        if !(0..256).contains(&p.y) {
            return false;
        }
        let k = key(p);
        if let Some(c) = self.chunks.get(&k) {
            let mut c = c.write();
            if c.cells[idx(p)] == v {
                return false;
            }
            c.cells[idx(p)] = v;
            c.dirty = true;
        } else {
            return false;
        }
        self.lighting.insert(k);
        self.active.insert(p);
        self.active.extend(DIR.map(|d| p + d));
        for x in -1..=1 {
            for z in -1..=1 {
                self.updates.insert(key(p + P::new(x, 0, z)));
            }
        }
        true
    }
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        (0..256)
            .rev()
            .find(|y| {
                let b = self.get(P::new(x, *y, z)) & 4095;
                !matches!(b, 0 | 36 | 43..=46)
            })
            .unwrap_or(66)
            + 1
    }
    pub fn near(&self, k: Key) -> [Option<Arc<RwLock<Chunk>>>; 9] {
        std::array::from_fn(|i| {
            self.chunks
                .get(&(k.0 + (i % 3) as i32 - 1, k.1 + (i / 3) as i32 - 1))
                .map(|v| v.value().clone())
        })
    }
}
pub fn height(v: u16) -> f32 {
    match v & 4095 {
        40 => 0.5,
        37 | 42 => 0.0625,
        41 => 0.25,
        20 | 21 => 1. - ((v >> 12) & 7) as f32 * 0.105,
        _ => 1.,
    }
}

#[test]
fn bounded_lru_and_fluid_resume() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(Arc::new(crate::gameplay::registry::load()?), 11);
    let p = P::new(7, 125, 7);
    w.insert((0, 0), Chunk::default());
    w.set(p, 20);
    w.retire((0, 0));
    w.simulate(5);
    assert!(w.scheduled().contains(&p));
    for i in 1..=23 {
        w.insert((i, 0), Chunk::default());
        w.retire((i, 0));
    }
    assert!(w.restore((0, 0)));
    w.simulate(10);
    assert_eq!(w.get(p - P::Y) & 4095, 20);
    w.retire((0, 0));
    w.insert((24, 0), Chunk::default());
    w.retire((24, 0));
    assert_eq!(w.cold.len(), 24);
    assert!(!w.restore((1, 0)));
    assert!(w.restore((0, 0)));
    Ok(())
}
