use crate::world::chunk::{height, World};
use glam::{IVec3 as P, Vec3};
use serde::{Deserialize, Serialize};
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Motion {
    pub vel: Vec3,
    pub grounded: bool,
    pub crouch: bool,
    pub fly: bool,
    pub grace: f32,
    pub fall: f32,
    pub stride: f32,
}
pub fn intersects(p: Vec3, h: f32, q: P) -> bool {
    let d = p - q.as_vec3();
    d.x > -0.3 && d.x < 1.3 && d.z > -0.3 && d.z < 1.3 && d.y > -h && d.y < 1.
}
fn sweep(w: &World, p: Vec3, size: Vec3, i: usize, mut movement: f32) -> f32 {
    if movement == 0. {
        return 0.;
    }
    let min = p - Vec3::new(size.x, 0., size.z);
    let max = p + size;
    let mut delta = Vec3::ZERO;
    delta[i] = movement;
    let lo = (min + delta.min(Vec3::ZERO)).floor().as_ivec3();
    let hi = (max + delta.max(Vec3::ZERO)).floor().as_ivec3();
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let q = P::new(x, y, z);
                let v = w.get(q);
                if !w.reg.block(v).solid {
                    continue;
                }
                let a = q.as_vec3();
                let b = a + Vec3::new(1., height(v), 1.);
                if (0..3).any(|j| i != j && (min[j] >= b[j] - 0.0001 || max[j] <= a[j] + 0.0001)) {
                    continue;
                }
                if movement > 0. && max[i] <= a[i] + 0.0001 {
                    movement = movement.min((a[i] - max[i]).max(0.))
                } else if movement < 0. && min[i] >= b[i] - 0.0001 {
                    movement = movement.max((b[i] - min[i]).min(0.))
                }
            }
        }
    }
    movement
}
pub fn slide(w: &World, p: &mut Vec3, delta: Vec3, size: Vec3, step: bool) -> [bool; 3] {
    let mut hit = [false; 3];
    for i in [1, 0, 2] {
        let mut d = sweep(w, *p, size, i, delta[i]);
        if i != 1 && step && d != delta[i] {
            let up = sweep(w, *p, size, 1, 0.55);
            let mut alt = *p + Vec3::Y * up;
            let more = sweep(w, alt, size, i, delta[i]);
            if more.abs() > d.abs() {
                alt[i] += more;
                p.y += up + sweep(w, alt, size, 1, -up);
                d = more
            }
        }
        p[i] += d;
        hit[i] = d != delta[i]
    }
    hit
}
impl Motion {
    pub fn eye(&self) -> f32 {
        if self.crouch {
            1.27
        } else {
            1.62
        }
    }
    pub fn advance(&mut self, w: &World, p: &mut Vec3, keys: u16, yaw: f32, spectator: bool) -> u8 {
        let held = |k: u16| keys & k != 0;
        let (sin, cos) = yaw.to_radians().sin_cos();
        let dir = Vec3::new(
            f32::from(held(8)) - f32::from(held(4)),
            0.,
            f32::from(held(2)) - f32::from(held(1)),
        )
        .normalize_or_zero();
        let wet = matches!(w.get(p.floor().as_ivec3()) & 4095, 20 | 21);
        self.crouch =
            held(32) || self.crouch && sweep(w, *p, Vec3::new(0.3, 1.5, 0.3), 1, 0.3) < 0.299;
        let speed = if self.fly {
            11.
        } else if wet {
            2.5
        } else if self.crouch {
            1.31
        } else if held(64) {
            5.612
        } else {
            4.317
        };
        let target = Vec3::new(dir.x * cos + dir.z * sin, 0., dir.z * cos - dir.x * sin) * speed;
        let size = Vec3::new(0.3, if self.crouch { 1.5 } else { 1.8 }, 0.3);
        let mut damage = 0;
        for _ in 0..10 {
            let dt = 0.005f32;
            let k = if self.grounded || self.fly { 14. } else { 3. };
            for i in [0, 2] {
                self.vel[i] += (target[i] - self.vel[i]) * (1. - (-k * dt).exp())
            }
            if self.grounded {
                self.grace = 0.08
            } else {
                self.grace -= dt
            }
            if self.fly {
                self.vel.y = (f32::from(held(16)) - f32::from(held(32))) * speed;
                self.fall = 0.
            } else if wet {
                self.vel.y = if held(16) { 3. } else { -1.8 };
                self.fall = 0.
            } else if held(16) && self.grace > 0. {
                self.vel.y = 9.;
                self.grace = 0.;
                self.grounded = false
            }
            let gravity = if wet || self.fly { 0. } else { 32. };
            let delta = self.vel * dt - Vec3::Y * 0.5 * gravity * dt * dt;
            self.vel.y = (self.vel.y - gravity * dt).max(-72.);
            let old = *p;
            let hit = if spectator {
                *p += delta;
                [false; 3]
            } else {
                slide(w, p, delta, size, self.grounded)
            };
            self.grounded = hit[1] && delta.y < 0.;
            if !wet && !self.fly {
                self.fall += (old.y - p.y).max(0.)
            }
            if self.grounded {
                damage = damage.max((self.fall - 3.).floor() as u8);
                self.fall = 0.;
                self.stride += Vec3::new(old.x - p.x, 0., old.z - p.z).length()
            }
            for (i, collided) in hit.into_iter().enumerate() {
                if collided {
                    self.vel[i] = 0.
                }
            }
        }
        damage
    }
}
#[test]
fn swept_and_step() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(std::sync::Arc::new(crate::gameplay::registry::load()?), 1);
    w.insert((0, 0), Default::default());
    let wall = P::new(4, 1, 1);
    w.set(wall, 1);
    let mut p = Vec3::new(1., 1., 1.5);
    let size = Vec3::new(0.3, 1.8, 0.3);
    assert!(slide(&w, &mut p, 10. * Vec3::X, size, false)[0]);
    assert!((p.x - 3.7).abs() < 0.001);
    w.set(wall, 40);
    slide(&w, &mut p, Vec3::X, size, true);
    assert!((p.y - 1.5).abs() < 0.001);
    assert!(slide(&w, &mut p, -Vec3::Y * 20., size, false)[1]);
    Ok(())
}
#[test]
fn jump_height_and_landing() -> Result<(), Box<dyn std::error::Error>> {
    let mut w = World::new(std::sync::Arc::new(crate::gameplay::registry::load()?), 9);
    w.insert((0, 0), Default::default());
    w.set(P::new(8, 0, 8), 1);
    let mut m = Motion {
        grounded: true,
        ..Default::default()
    };
    let mut p = Vec3::new(8.5, 1., 8.5);
    let mut peak = p.y;
    for t in 0..12 {
        m.advance(&w, &mut p, if t == 0 { 16 } else { 0 }, 0., false);
        peak = peak.max(p.y)
    }
    assert!((peak - 2.266).abs() < 0.02);
    assert!(m.grounded);
    assert_eq!(p.y, 1.);
    Ok(())
}
