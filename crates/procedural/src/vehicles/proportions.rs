//! A body kind's own wheelbase and height. Kinds that share a body (the
//! hatchback on the sedan's) are built on its wheelbase, then stretched
//! here: the car is drawn out or drawn in between its wheel arches only,
//! so the arches stay round their wheels and the nose and tail keep
//! their shape, and its upper part is raised or lowered above a line
//! under the windows, so the wheels, arches and sills stay as they are.
//! Both bends ease in and out, so no highlight breaks where they start.
//! Everything placed on the car (seats, wheels, lamps, steering wheel,
//! signs, doors) moves with the body.

use glam::DVec3;

use super::shell::smoothstep;
use super::{Mesh, Vehicle};

/// A body kind's size where it differs from the body it's built on.
#[derive(Clone, Copy, Debug)]
pub struct Proportions {
    /// The axles the body was drawn round (Z, metres) and how far round
    /// each the body only moves with its wheels (past its arch's lip).
    pub axles: (f64, f64),
    pub arch_reach: f64,
    /// The wheelbase it's to have (metres).
    pub wheelbase: f64,
    /// Its height to the roof's top (metres; `None` keeps the body's),
    /// and the height below which nothing moves (under the side windows).
    pub height: Option<f64>,
    pub height_from: f64,
    /// How far the whole car but its wheels is lifted (metres): a taller
    /// ride height on the same wheels' places.
    pub lift: f64,
}

/// The stretch along the car (Z) from `p`: what each Z becomes, and how
/// fast that changes there.
struct Along {
    front: f64,
    back: f64,
    ease: f64,
    shift: f64,
    rate: f64,
}

impl Along {
    fn new(p: &Proportions) -> Along {
        let (front, back) = (p.axles.0 + p.arch_reach, p.axles.1 - p.arch_reach);
        let ease = ((back - front) / 3.0).min(0.4);
        let shorter = (p.axles.1 - p.axles.0) - p.wheelbase;
        Along {
            front,
            back,
            ease,
            shift: shorter / 2.0,
            // How much the middle's rate falls short of 1, so that the
            // rate's whole shortfall between the arches is `shorter`.
            rate: shorter / ((back - front) - ease),
        }
    }

    /// How much of the shortfall applies at `z` (0 by the arches, 1
    /// between them), and its sum from the front arch to `z`.
    fn weight(&self, z: f64) -> (f64, f64) {
        // smoothstep(0, 1, t) = 3t² - 2t³; its sum from 0 to t is t³ - t⁴/2.
        let sum = |t: f64| {
            let t = t.clamp(0.0, 1.0);
            t * t * t - t * t * t * t / 2.0
        };
        let up = |z: f64| smoothstep(self.front, self.front + self.ease, z);
        let down = |z: f64| 1.0 - smoothstep(self.back - self.ease, self.back, z);
        let w = up(z).min(down(z));
        let rise = self.ease * sum((z - self.front) / self.ease);
        let middle = (z.min(self.back - self.ease) - (self.front + self.ease)).max(0.0);
        let fall = if z > self.back - self.ease {
            let t = ((z - (self.back - self.ease)) / self.ease).min(1.0);
            // The falling ease's sum is its length less the rising one's.
            self.ease * (t - sum(t))
        } else {
            0.0
        };
        (w, rise + middle + fall)
    }

    fn z(&self, z: f64) -> f64 {
        let (_, sum) = self.weight(z);
        z + self.shift - self.rate * sum
    }

    fn rate_at(&self, z: f64) -> f64 {
        1.0 - self.rate * self.weight(z).0
    }
}

/// The rise or fall above `from`, easing in over `ease`.
struct Up {
    from: f64,
    ease: f64,
    scale: f64,
    lift: f64,
}

impl Up {
    fn y(&self, y: f64) -> f64 {
        self.raised(y) + self.lift
    }

    fn raised(&self, y: f64) -> f64 {
        if y <= self.from {
            return y;
        }
        // The rate goes from 1 to `scale` over the ease, as a smoothstep.
        let t = ((y - self.from) / self.ease).min(1.0);
        let eased = self.ease * (t - (1.0 - self.scale) * (t * t * t - t * t * t * t / 2.0));
        let past = (y - self.from - self.ease).max(0.0) * self.scale;
        self.from + eased + past
    }

    fn rate_at(&self, y: f64) -> f64 {
        if y <= self.from {
            return 1.0;
        }
        let t = ((y - self.from) / self.ease).min(1.0);
        1.0 - (1.0 - self.scale) * (3.0 * t * t - 2.0 * t * t * t)
    }
}

struct Warp {
    along: Along,
    up: Up,
}

impl Warp {
    fn point(&self, p: DVec3) -> DVec3 {
        DVec3::new(p.x, self.up.y(p.y), self.along.z(p.z))
    }

    /// A direction at `p` (a lamp's aim).
    fn direction(&self, p: DVec3, d: DVec3) -> DVec3 {
        DVec3::new(
            d.x,
            d.y * self.up.rate_at(p.y),
            d.z * self.along.rate_at(p.z),
        )
        .normalize_or_zero()
    }

    /// A surface's normal at `p`: across the stretch it turns the other
    /// way from a direction.
    fn normal(&self, p: DVec3, n: DVec3) -> DVec3 {
        DVec3::new(
            n.x,
            n.y / self.up.rate_at(p.y),
            n.z / self.along.rate_at(p.z),
        )
        .normalize_or_zero()
    }

    fn mesh(&self, mesh: &mut Mesh) {
        for (_, body) in &mut mesh.bodies {
            for (p, n) in body.positions.iter_mut().zip(&mut body.normals) {
                let at = DVec3::from(p.map(f64::from));
                let normal = self.normal(at, DVec3::from(n.map(f64::from)));
                *p = self.point(at).as_vec3().to_array();
                *n = normal.as_vec3().to_array();
            }
            for piece in &mut body.pieces {
                for corner in piece {
                    *corner = self
                        .point(DVec3::from(corner.map(f64::from)))
                        .as_vec3()
                        .to_array();
                }
            }
        }
    }
}

/// The roof's top: the highest point of the body.
fn top(mesh: &Mesh) -> f64 {
    mesh.bodies
        .iter()
        .flat_map(|(_, body)| &body.positions)
        .map(|p| f64::from(p[1]))
        .fold(f64::MIN, f64::max)
}

/// `vehicle` (built on a body drawn round `p.axles`) given `p`'s
/// wheelbase and height.
pub fn apply(vehicle: &mut Vehicle, p: &Proportions) {
    let from = p.height_from;
    // The rate above `from` eases from 1 to `scale` over `ease`, so the
    // roof rises by `ease * (1 + scale) / 2` over the ease and by `scale`
    // a metre past it.
    let ease = 0.15;
    let have = top(&vehicle.body) - from;
    let want = p.height.map_or(have, |height| height - from);
    let scale = (want - ease / 2.0) / (have - ease / 2.0);
    let warp = Warp {
        along: Along::new(p),
        up: Up {
            from,
            ease,
            scale,
            lift: p.lift,
        },
    };
    warp.mesh(&mut vehicle.body);
    for door in &mut vehicle.doors {
        warp.mesh(&mut door.mesh);
        door.hinge = warp.point(door.hinge);
    }
    for wheel in &mut vehicle.wheels {
        wheel.at = DVec3::new(wheel.at.x, wheel.at.y, warp.along.z(wheel.at.z));
    }
    for seat in &mut vehicle.seats {
        seat.at = warp.point(seat.at);
        seat.stand_at = seat.stand_at.map(|at| warp.point(at));
    }
    vehicle.steering_axis = warp.direction(vehicle.steering_at, vehicle.steering_axis);
    vehicle.steering_at = warp.point(vehicle.steering_at);
    for light in &mut vehicle.lights {
        light.toward = warp.direction(light.at, light.toward);
        light.at = warp.point(light.at);
    }
    vehicle.exit = warp.point(vehicle.exit);
    for sign in &mut vehicle.signs {
        sign.at = warp.point(sign.at);
    }
    for doorway in &mut vehicle.doorways {
        doorway.low = warp.point(doorway.low);
        doorway.high = warp.point(doorway.high);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Proportions = Proportions {
        axles: (-1.41, 1.41),
        arch_reach: 0.55,
        wheelbase: 2.65,
        height: Some(1.4),
        lift: 0.0,
        height_from: 0.9,
    };

    #[test]
    fn the_axles_land_on_the_new_wheelbase_and_the_arches_only_move() {
        let along = Along::new(&P);
        let (front, back) = (along.z(P.axles.0), along.z(P.axles.1));
        assert!((back - front - P.wheelbase).abs() < 1e-9, "{front} {back}");
        assert!((front + back).abs() < 1e-9, "the wheelbase stays centred");
        for z in [-2.4, -1.41, -0.87, 0.87, 1.41, 2.4] {
            assert!((along.rate_at(z) - 1.0).abs() < 1e-9, "z {z} is stretched");
        }
        // The stretch is smooth and never folds back.
        let mut last = along.z(-3.0);
        for k in 1..=600 {
            let z = -3.0 + k as f64 * 0.01;
            let now = along.z(z);
            assert!(now > last);
            let slope = (now - last) / 0.01;
            assert!((slope - along.rate_at(z - 0.005)).abs() < 1e-3, "z {z}");
            last = now;
        }
    }

    #[test]
    fn the_roof_lands_at_the_height_asked_for_and_nothing_low_moves() {
        let up = Up {
            from: 0.9,
            ease: 0.15,
            scale: (0.5 - 0.075) / (0.565 - 0.075),
            lift: 0.0,
        };
        assert!((up.y(1.465) - 1.4).abs() < 1e-9, "{}", up.y(1.465));
        assert_eq!(up.y(0.5), 0.5);
        let mut last = up.y(0.9);
        for k in 1..=60 {
            let y = 0.9 + k as f64 * 0.01;
            let now = up.y(y);
            assert!((((now - last) / 0.01) - up.rate_at(y - 0.005)).abs() < 1e-3);
            last = now;
        }
    }
}
