use buildshaft::{gameplay::registry, meshing::greedy, world::chunk::*};
use glam::{IVec3, Vec3};
use std::{
    io::{self, Write},
    sync::Arc,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(Arc::new(registry::load()?), 7);
    w.insert((0, 0), Chunk::default());
    for (x, v) in [(0, 1), (2, 10), (4, 20)] {
        w.set(IVec3::new(x, 20, 0), v);
    }
    let bytes = greedy::build((0, 0), w.near((0, 0)), &w.reg, Vec3::ZERO);
    io::stdout().write_all(&bytes)?;
    Ok(())
}
