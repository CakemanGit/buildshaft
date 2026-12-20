use crate::world::chunk::{height, World};
use glam::{IVec3 as P, Vec3};
use serde::Serialize;
#[derive(Serialize, Clone, Copy, Debug)]
pub struct Hit {
    pub p: P,
    pub n: P,
    pub distance: f32,
}
pub fn trace(
    origin: Vec3,
    direction: Vec3,
    limit: f32,
    mut test: impl FnMut(P) -> f32,
) -> Option<Hit> {
    if !origin.is_finite()
        || !direction.is_finite()
        || direction.length_squared() < 1e-10
        || !(0.0..=500.).contains(&limit)
    {
        return None;
    }
    let d = direction.normalize();
    let mut p = origin.floor().as_ivec3();
    let step = d.signum().as_ivec3();
    let delta = d.abs().recip();
    let mut next = Vec3::splat(f32::INFINITY);
    for i in 0..3 {
        if d[i] != 0. {
            next[i] = ((p[i] + step[i].max(0)) as f32 - origin[i]) / d[i]
        }
    }
    let mut distance = 0.;
    let mut n = P::ZERO;
    while distance <= limit {
        let h = test(p);
        let i = if next.x <= next.y && next.x <= next.z {
            0
        } else if next.y <= next.z {
            1
        } else {
            2
        };
        if h > 0. {
            let top = p.y as f32 + h;
            if origin.y + distance * d.y <= top + 0.0001 {
                return Some(Hit { p, n, distance });
            }
            if d.y < 0. {
                let t = (top - origin.y) / d.y;
                if t <= next[i].min(limit) {
                    return Some(Hit {
                        p,
                        n: P::Y,
                        distance: t,
                    });
                }
            }
        }
        distance = next[i];
        p[i] += step[i];
        next[i] += delta[i];
        n = P::ZERO;
        n[i] = -step[i];
    }
    None
}
pub fn cast(w: &World, origin: Vec3, d: Vec3, liquid: bool) -> Option<Hit> {
    trace(origin, d, 5.5, |p| match w.get(p) & 4095 {
        0 => 0.,
        20 | 21 if !liquid => 0.,
        _ => height(w.get(p)),
    })
}
pub fn walls(w: &World, a: Vec3, b: Vec3) -> u32 {
    let mut count = 0;
    trace(a, b - a, a.distance(b), |p| {
        if w.reg.block(w.get(p)).solid {
            count += 1
        }
        0.
    });
    count
}
#[test]
fn dda_axes_and_range() {
    let h = trace(Vec3::splat(0.5), Vec3::NEG_X, 5.5, |p| {
        if p.x == -6 {
            1.
        } else {
            0.
        }
    });
    assert!(h.is_some_and(|v| v.n == P::X && v.distance == 5.5));
    assert!(trace(Vec3::ZERO, Vec3::Z, 5.5, |p| if p.z == 6 { 1. } else { 0. }).is_none());
    assert!(
        trace(Vec3::new(0.5, 2., 0.5), Vec3::NEG_Y, 5., |p| if p.y == 0 {
            0.5
        } else {
            0.
        })
        .is_some_and(|v| v.distance == 1.5)
    )
}
