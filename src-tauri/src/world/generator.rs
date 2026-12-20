use super::chunk::*;
use glam::IVec3 as P;
use noise::{MultiFractal, NoiseFn, OpenSimplex, Perlin, RidgedMulti};
pub fn roll(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
pub fn generate(seed: u64, k: Key) -> Chunk {
    let mut c = Chunk::default();
    let s = roll(seed) as u32;
    let continent = OpenSimplex::new(s);
    let temp = OpenSimplex::new(s ^ 2);
    let wet = OpenSimplex::new(s ^ 3);
    let cave = OpenSimplex::new(s ^ 4);
    let tunnel = OpenSimplex::new(s ^ 5);
    let ridge = RidgedMulti::<Perlin>::new(s ^ 6).set_octaves(4);
    let mut r = seed ^ (k.0 as u32 as u64) << 32 ^ k.1 as u32 as u64;
    let mut rand = |n: i32| {
        r = roll(r);
        (r % n as u64) as i32
    };
    for z in -2..18 {
        for x in -2..18 {
            let a = (k.0 * 16 + x) as f64;
            let b = (k.1 * 16 + z) as f64;
            let land = continent.get([a * 0.002, b * 0.002]);
            let t = temp.get([a * 0.0015, b * 0.0015]);
            let w = wet.get([a * 0.0015, b * 0.0015]);
            let peaks = ridge.get([a * 0.005, b * 0.005]).max(0.);
            let h = (69.
                + land * 32.
                + peaks * peaks * (land * 170.).clamp(0., 110.)
                + continent.get([a * 0.025, b * 0.025]) * 5.)
                .clamp(18., 180.) as i32;
            let biome = if h > 116 || t < -0.5 {
                5
            } else if t > 0.25 && w < 0. {
                3
            } else if w > 0.25 && h < 68 {
                6
            } else if t < -0.18 {
                4
            } else if w > 0.08 {
                2
            } else {
                1
            };
            let mut place = |x, y, z, id| {
                if (0..16).contains(&x) && (0..16).contains(&z) {
                    c.cells[idx(P::new(x, y, z))] = id
                }
            };
            let tree = roll(seed ^ (a as i32 as u32 as u64) << 32 ^ b as i32 as u32 as u64);
            if h > 63
                && biome != 5
                && tree % 1000
                    < match biome {
                        2 => 53,
                        4 => 37,
                        6 => 28,
                        _ => 10,
                    }
            {
                if biome != 3 {
                    for dy in 3..=6 {
                        let d = if dy > 4 { 1 } else { 2 };
                        for dz in -d..=d {
                            for dx in -d..=d {
                                if dx * dx + dz * dz <= d * d + 1 {
                                    place(x + dx, h + dy, z + dz, 10);
                                    if biome == 6 && dy == 3 && dx == 2 && dz == 0 {
                                        place(x + dx, h + 2, z, 46)
                                    }
                                }
                            }
                        }
                    }
                }
                for dy in 1..=if biome == 3 { 3 } else { 5 } {
                    place(
                        x,
                        h + dy,
                        z,
                        match biome {
                            3 => 35,
                            4 => 33,
                            2 if tree % 3 == 0 => 31,
                            _ => 9,
                        },
                    )
                }
            } else if h > 63 && tree % 11 == 0 && biome != 5 {
                place(
                    x,
                    h + 1,
                    z,
                    match biome {
                        1 if tree % 4 == 0 => 43,
                        3 => 45,
                        4 => 44,
                        _ => 36,
                    },
                )
            }
            if !(0..16).contains(&x) || !(0..16).contains(&z) {
                continue;
            }
            c.biome[(x + z * 16) as usize] = biome;
            for y in 0..=h.max(62) {
                let f = y as f64;
                let block = if y == 0 || y < 5 && rand(5) > y {
                    6
                } else if y > h {
                    if y == 62 && biome == 5 {
                        25
                    } else {
                        20
                    }
                } else if y < 58
                    && y < h - 3
                    && (cave.get([a * 0.025, f * 0.025, b * 0.025]) > 0.43
                        || tunnel.get([a * 0.06, f * 0.06, b * 0.06]).abs() < 0.059
                            && cave.get([a * 0.035, f * 0.04, b * 0.035]).abs() < 0.19)
                {
                    if y <= 10 {
                        21
                    } else {
                        0
                    }
                } else if y < h - 5 {
                    1
                } else if biome == 3 && y <= h - 4 {
                    23
                } else if biome == 6 && h < 63 {
                    26
                } else if h < 64 || biome == 3 {
                    7
                } else if y < h {
                    3
                } else if biome == 4 {
                    47
                } else if biome == 5 {
                    24
                } else {
                    2
                };
                c.cells[idx(P::new(x, y, z))] = block;
            }
        }
    }
    for (id, top, min, max, count) in [
        (12, 128, 8, 16, 20),
        (13, 64, 4, 9, 16),
        (14, 32, 4, 8, 4),
        (16, 16, 4, 8, 6),
        (15, 15, 2, 6, 2),
    ] {
        for _ in 0..count {
            let mut p = P::new(rand(16), 5 + rand(top - 4), rand(16));
            for _ in 0..min + rand(max - min + 1) {
                let i = idx(p);
                if c.cells[i] == 1 {
                    c.cells[i] = id
                }
                p = (p + DIR[rand(6) as usize]).clamp(P::new(0, 5, 0), P::new(15, top, 15));
            }
        }
    }
    c
}
#[test]
fn repeatable() {
    let a = generate(9, (-2, 1));
    assert_eq!(a.cells, generate(9, (-2, 1)).cells);
    assert!(a.cells[..256].iter().all(|v| *v == 6));
}
