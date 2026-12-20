use crate::{gameplay::registry::Registry, world::chunk::*};
use bytemuck::{Pod, Zeroable};
use glam::{IVec3 as P, Vec3};
use parking_lot::RwLock;
use std::sync::Arc;
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    packed: u32,
}
const _: () = assert!(std::mem::size_of::<Vertex>() == 24);
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Face {
    v: u16,
    light: u8,
    tint: u8,
    ao: [u8; 4],
}
type Layer = (Vec<Vertex>, Vec<u32>);
fn quad(layer: &mut Layer, p: P, u: P, v: P, f: Face, n: usize, tile: u8) {
    let (verts, ids) = layer;
    let base = verts.len() as u32;
    let d = DIR[n];
    let h = height(f.v);
    for (i, (a, b)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        let mut q = (p + d.max(P::ZERO) + u * a + v * b).as_vec3();
        if matches!(f.v & 4095, 22 | 36 | 38 | 43..=46) {
            if n == 2 {
                q.x = p.x as f32 + 0.5
            }
            if n == 4 {
                q.z = p.z as f32 + 0.5
            }
        }
        if h != 1. && q.y > p.y as f32 {
            q.y = p.y as f32 + h
        }
        let packed = n as u32
            | ((f.ao[i] as u32) << 6)
            | ((f.light as u32) << 8)
            | ((f.tint as u32) << 16)
            | ((if f.v & 4095 == 20 {
                1
            } else if f.v & 4095 == 10 {
                2
            } else {
                0
            }) << 24);
        verts.push(Vertex {
            pos: q.to_array(),
            uv: [(tile % 16) as f32 / 16., (tile / 16) as f32 / 16.],
            packed,
        });
    }
    let order = if f.ao[0] + f.ao[2] > f.ao[1] + f.ao[3] {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 1, 3, 1, 2, 3]
    };
    ids.extend(order.map(|i| base + i));
}
pub fn build(k: Key, chunks: [Option<Arc<RwLock<Chunk>>>; 9], r: &Registry, eye: Vec3) -> Vec<u8> {
    let locked = chunks.each_ref().map(|c| c.as_ref().map(|c| c.read()));
    let Some(center) = &locked[4] else {
        return vec![];
    };
    let at = |p: P| {
        if !(0..256).contains(&p.y) {
            return (0, if p.y > 0 { 240 } else { 0 });
        }
        let n = 4 + (p.x >> 4) + (p.z >> 4) * 3;
        locked[n as usize]
            .as_ref()
            .map_or((0, 240), |c| (c.cells[idx(p)], c.light[idx(p)]))
    };
    let occludes = |p| r.block(at(p).0).opacity == 15;
    let mut layers: [Layer; 3] = Default::default();
    let top = center
        .cells
        .iter()
        .rposition(|v| *v != 0)
        .map_or(1, |i| 1 + (i >> 8) as i32);
    for (n, d) in DIR.into_iter().enumerate() {
        let (u, v) = match n {
            0 => (P::Z, P::X),
            1 => (P::X, P::Z),
            2 => (P::Y, P::Z),
            3 => (P::Z, P::Y),
            4 => (P::X, P::Y),
            _ => (P::Y, P::X),
        };
        let dims = P::new(16, top, 16);
        let w = dims.dot(u) as usize;
        let h = dims.dot(v) as usize;
        let mut mask = vec![Face::default(); w * h];
        for plane in 0..dims.dot(d.abs()) {
            let origin = d.abs() * plane;
            for j in 0..h {
                for i in 0..w {
                    let p = origin + u * i as i32 + v * j as i32;
                    let a = idx(p);
                    let b = center.cells[a];
                    if b == 0 {
                        continue;
                    }
                    let def = r.block(b);
                    let cross = matches!(b & 4095, 22 | 36 | 38 | 43..=46);
                    if cross && !matches!(n, 2 | 4) {
                        continue;
                    }
                    let (other, l) = at(p + d);
                    if !cross
                        && other != 0
                        && (other == b || r.block(other).opacity == 15 && height(b) == 1.)
                    {
                        continue;
                    }
                    let ao = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(x, y)| {
                        let t = p + d;
                        let a = occludes(t + u * x) as u8;
                        let b = occludes(t + v * y) as u8;
                        if a + b == 2 {
                            0
                        } else {
                            3 - a - b - occludes(t + u * x + v * y) as u8
                        }
                    });
                    mask[j * w + i] = Face {
                        v: b,
                        light: (l & 240) | ((l & 15).max(center.light[a] & 15)),
                        tint: if def.biome_tint && (b != 2 || n == 0) {
                            center.biome[a & 255]
                        } else {
                            0
                        },
                        ao,
                    };
                }
            }
            for j in 0..h {
                for i in 0..w {
                    let pos = j * w + i;
                    let f = mask[pos];
                    if f.v == 0 {
                        continue;
                    }
                    let mut width = 1;
                    let mut rows = 1;
                    if height(f.v) == 1. && !matches!(f.v & 4095, 22 | 36 | 38 | 43..=46) {
                        while i + width < w && mask[pos + width] == f {
                            width += 1
                        }
                        while j + rows < h
                            && mask[pos + rows * w..pos + rows * w + width]
                                .iter()
                                .all(|t| *t == f)
                        {
                            rows += 1
                        }
                    }
                    for y in 0..rows {
                        mask[pos + y * w..pos + y * w + width].fill(Face::default())
                    }
                    let b = r.block(f.v);
                    let layer = match b.layer.as_str() {
                        "cutout" => 1,
                        "translucent" => 2,
                        _ => 0,
                    };
                    quad(
                        &mut layers[layer],
                        origin + u * i as i32 + v * j as i32,
                        u * width as i32,
                        v * rows as i32,
                        f,
                        n,
                        b.tile(n, f.v >> 12),
                    );
                }
            }
        }
    }
    drop(locked);
    let (verts, indices) = &mut layers[2];
    let e = eye - Vec3::new((k.0 * 16) as f32, 0., (k.1 * 16) as f32);
    let mut quads: Vec<[u32; 6]> = indices
        .chunks_exact(6)
        .map(|q| std::array::from_fn(|i| q[i]))
        .collect();
    quads.sort_unstable_by_key(|q| {
        let i = q[0] as usize;
        let mid = (Vec3::from(verts[i].pos) + Vec3::from(verts[i + 2].pos)) * 0.5;
        std::cmp::Reverse(mid.distance_squared(e).to_bits())
    });
    indices.clear();
    indices.extend(quads.into_iter().flatten());
    let header = [
        0x42534d48,
        k.0 as u32,
        k.1 as u32,
        layers[0].0.len() as u32,
        layers[0].1.len() as u32,
        layers[1].0.len() as u32,
        layers[1].1.len() as u32,
        layers[2].0.len() as u32,
    ];
    let mut bytes = bytemuck::cast_slice::<_, u8>(&header).to_vec();
    for (vertices, indices) in &layers {
        bytes.extend_from_slice(bytemuck::cast_slice(vertices));
        bytes.extend_from_slice(bytemuck::cast_slice(indices))
    }
    bytes
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn greedy_seam() -> Result<(), Box<dyn std::error::Error>> {
        let mut w = World::new(Arc::new(crate::gameplay::registry::load()?), 42);
        for x in -1..=0 {
            w.insert((x, 0), Chunk::default())
        }
        for x in -2..=0 {
            w.set(P::new(x, 1, 8), 1);
        }
        let packet = || build((-1, 0), w.near((-1, 0)), &w.reg, Vec3::ZERO);
        let b = packet();
        assert_eq!(b.len(), 32 + 5 * (4 * 24 + 6 * 4));
        assert_eq!(&b[..4], &0x42534d48u32.to_le_bytes());
        w.updates.clear();
        w.set(P::new(0, 1, 8), 0);
        assert!(w.updates.contains(&(-1, 0)));
        assert_eq!(
            build((-1, 0), w.near((-1, 0)), &w.reg, Vec3::ZERO).len(),
            32 + 6 * 120
        );
        Ok(())
    }
}
