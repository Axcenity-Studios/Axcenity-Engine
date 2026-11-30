//! A character's predicted path (MM2): where it will be, and which way it
//! will face, a short time ahead, from where it means to go.
//!
//! Each frame the host gives an Animator an intent (a velocity across the
//! ground and a way to face: the Humanoid from its controller, or a script
//! with `SetTrajectory`). A simulated character follows it on critically
//! damped springs, so its velocity and turn change smoothly however
//! suddenly the input does, and the springs' exact solution says where it
//! will be at each of [`TIMES`] (Daniel Holden, *Spring-It-On: The Game
//! Developer's Spring-Roll-Call*, 2021). Motion matching (MM3, MM4)
//! compares this path with the paths in its database.
//!
//! The path starts where the character is (its MeshPart, on its own
//! height) and how it faces now, so it never drifts from the body.

use glam::Vec3;

use crate::inertialize::spring;

/// The seconds ahead the path is predicted for, after the point for now.
pub const TIMES: [f32; 3] = [1.0 / 3.0, 2.0 / 3.0, 1.0];

/// How quickly the simulated character follows its intent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Springs {
    /// Seconds for its velocity to close half the gap to the one wanted.
    pub velocity: f32,
    /// Seconds for its facing to turn half the way to the one wanted.
    pub facing: f32,
}

impl Default for Springs {
    fn default() -> Self {
        Self {
            velocity: 0.2,
            facing: 0.2,
        }
    }
}

/// The simulated character, carried from frame to frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Simulated {
    pub velocity: Vec3,
    pub acceleration: Vec3,
    /// Radians a second around up.
    pub turn_rate: f32,
}

/// Where the path is at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub time: f32,
    pub position: Vec3,
    /// Radians around up, 0 facing -Z.
    pub facing: f32,
}

impl Simulated {
    /// Moves on `dt` seconds toward `velocity` and toward facing `facing`
    /// from `facing_now` (radians).
    pub fn step(
        &mut self,
        velocity: Vec3,
        facing_now: f32,
        facing: f32,
        dt: f32,
        springs: Springs,
    ) {
        if !(dt.is_finite() && dt > 0.0) {
            return;
        }
        let goal = flat(velocity);
        let (_, v, a) = moved(
            Vec3::ZERO,
            self.velocity,
            self.acceleration,
            goal,
            dt,
            springs.velocity,
        );
        self.velocity = v;
        self.acceleration = a;
        let left = wrap(facing_now - facing);
        let (_, rate) = spring(
            Vec3::new(left, 0.0, 0.0),
            Vec3::new(self.turn_rate, 0.0, 0.0),
            dt,
            springs.facing,
        );
        self.turn_rate = if rate.x.is_finite() { rate.x } else { 0.0 };
    }

    /// The path from `position` facing `facing_now`, with the character
    /// still heading for `velocity` and `facing`: the point for now, then
    /// one for each of [`TIMES`].
    pub fn predict(
        &self,
        position: Vec3,
        facing_now: f32,
        velocity: Vec3,
        facing: f32,
        springs: Springs,
    ) -> Vec<Point> {
        let goal = flat(velocity);
        let left = wrap(facing_now - facing);
        let mut points = vec![Point {
            time: 0.0,
            position,
            facing: facing_now,
        }];
        for time in TIMES {
            let (at, _, _) = moved(
                position,
                self.velocity,
                self.acceleration,
                goal,
                time,
                springs.velocity,
            );
            let (turn, _) = spring(
                Vec3::new(left, 0.0, 0.0),
                Vec3::new(self.turn_rate, 0.0, 0.0),
                time,
                springs.facing,
            );
            points.push(Point {
                time,
                position: Vec3::new(at.x, position.y, at.z),
                facing: wrap(facing + turn.x),
            });
        }
        points
    }
}

/// A character at `x` moving at `v` and speeding up at `a`, its velocity
/// pulled toward `goal` by a critically damped spring: where it is, how
/// fast it moves and how fast it speeds up `t` seconds later.
pub fn moved(x: Vec3, v: Vec3, a: Vec3, goal: Vec3, t: f32, half_life: f32) -> (Vec3, Vec3, Vec3) {
    if !(half_life.is_finite() && half_life > 1e-5) {
        return (x + goal * t, goal, Vec3::ZERO);
    }
    let y = 2.0 * std::f32::consts::LN_2 / half_life;
    let j0 = v - goal;
    let j1 = a + j0 * y;
    let decay = (-y * t).exp();
    let at = decay * (-j1 / (y * y) + (-j0 - j1 * t) / y) + j1 / (y * y) + j0 / y + goal * t + x;
    let speed = decay * (j0 + j1 * t) + goal;
    let speeding = decay * (a - j1 * y * t);
    (at, speed, speeding)
}

/// The way a velocity across the ground goes, as a facing (0 is -Z);
/// `None` when it's too slow to say.
pub fn facing_of(velocity: Vec3) -> Option<f32> {
    let flat = flat(velocity);
    (flat.length() > 1e-3).then(|| (-flat.x).atan2(-flat.z))
}

/// The way a facing looks across the ground.
pub fn direction_of(facing: f32) -> Vec3 {
    Vec3::new(-facing.sin(), 0.0, -facing.cos())
}

/// An angle the short way round, from -π to π.
pub fn wrap(angle: f32) -> f32 {
    if !angle.is_finite() {
        return 0.0;
    }
    let tau = std::f32::consts::TAU;
    let wrapped = (angle + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    if wrapped <= -std::f32::consts::PI {
        wrapped + tau
    } else {
        wrapped
    }
}

fn flat(v: Vec3) -> Vec3 {
    let flat = Vec3::new(v.x, 0.0, v.z);
    if flat.is_finite() { flat } else { Vec3::ZERO }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(sim: &mut Simulated, velocity: Vec3, facing_now: &mut f32, seconds: f32) {
        let goal = facing_of(velocity).unwrap_or(*facing_now);
        for _ in 0..(seconds / DT).round() as usize {
            sim.step(velocity, *facing_now, goal, DT, Springs::default());
            // The body turns as the simulation does.
            *facing_now = wrap(*facing_now + sim.turn_rate * DT);
        }
    }

    #[test]
    fn steady_input_predicts_a_straight_line_at_its_speed() {
        let mut sim = Simulated::default();
        let velocity = Vec3::new(3.0, 0.0, -4.0);
        let mut facing = facing_of(velocity).unwrap();
        run(&mut sim, velocity, &mut facing, 3.0);
        let start = Vec3::new(10.0, 2.0, 5.0);
        let points = sim.predict(start, facing, velocity, facing, Springs::default());
        assert_eq!(points.len(), 1 + TIMES.len());
        for point in &points {
            let want = start + velocity * point.time;
            assert!((point.position - want).length() < 1e-3, "{point:?}");
            assert!((point.facing - facing).abs() < 1e-4);
        }
    }

    #[test]
    fn standing_still_predicts_staying_put() {
        let sim = Simulated::default();
        let points = sim.predict(Vec3::ONE, 0.5, Vec3::ZERO, 0.5, Springs::default());
        assert!(
            points
                .iter()
                .all(|p| p.position == Vec3::ONE && p.facing == 0.5)
        );
    }

    #[test]
    fn a_turn_in_the_input_bends_the_path_smoothly() {
        // Walking -Z, then the input turns to +X.
        let mut sim = Simulated::default();
        let ahead = Vec3::new(0.0, 0.0, -2.0);
        let mut facing = 0.0;
        run(&mut sim, ahead, &mut facing, 2.0);
        let right = Vec3::new(2.0, 0.0, 0.0);
        let turned = facing_of(right).unwrap();
        sim.step(right, facing, turned, DT, Springs::default());
        let points = sim.predict(Vec3::ZERO, facing, right, turned, Springs::default());
        // Each step of the path heads further round, from -Z toward +X.
        let headings: Vec<f32> = points
            .windows(2)
            .map(|pair| facing_of(pair[1].position - pair[0].position).unwrap())
            .collect();
        for pair in headings.windows(2) {
            assert!(
                wrap(pair[1] - turned).abs() < wrap(pair[0] - turned).abs(),
                "{headings:?}"
            );
        }
        assert!(points[1].position.z < 0.0, "it carries on ahead at first");
        assert!(
            points.last().unwrap().position.x > 0.5,
            "and then goes right"
        );
        // Its facing turns toward the new way the same way round.
        for pair in points.windows(2) {
            assert!(
                wrap(pair[1].facing - turned).abs() <= wrap(pair[0].facing - turned).abs() + 1e-5
            );
        }
    }

    #[test]
    fn the_spring_character_matches_stepping_frame_by_frame() {
        let (mut x, mut v, mut a) = (Vec3::ZERO, Vec3::X, Vec3::ZERO);
        let goal = Vec3::new(0.0, 0.0, 3.0);
        for _ in 0..60 {
            (x, v, a) = moved(x, v, a, goal, DT, 0.2);
        }
        let (whole, speed, _) = moved(Vec3::ZERO, Vec3::X, Vec3::ZERO, goal, 1.0, 0.2);
        assert!((x - whole).length() < 1e-3 && (v - speed).length() < 1e-3);
    }

    #[test]
    fn angles_wrap_the_short_way() {
        assert!((wrap(3.0 * std::f32::consts::PI) - std::f32::consts::PI).abs() < 1e-5);
        assert!((wrap(-0.5) + 0.5).abs() < 1e-6);
        assert_eq!(facing_of(Vec3::NEG_Z), Some(0.0));
        assert!((direction_of(1.0) - direction_of(1.0 + std::f32::consts::TAU)).length() < 1e-5);
    }
}
