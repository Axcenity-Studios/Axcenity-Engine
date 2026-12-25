//! A photo "taken" by a known camera (points projected through it) gives
//! that camera back.

use super::*;

/// A level camera at `position` looking at `target` with a vertical field
/// of view of `fov` degrees, on a photo `aspect` wide.
struct Shot {
    position: Vec3,
    forward: Vec3,
    fov: f32,
    aspect: f32,
}

impl Shot {
    fn new(position: Vec3, target: Vec3, fov: f32, aspect: f32) -> Shot {
        Shot {
            position,
            forward: (target - position).normalize(),
            fov,
            aspect,
        }
    }

    /// Where `point` is on the photo, as a fraction from its top left.
    fn photo(&self, point: Vec3) -> Vec2 {
        let right = self.forward.cross(Vec3::Y).normalize();
        let up = right.cross(self.forward);
        let focal = 1.0 / (self.fov.to_radians() / 2.0).tan();
        let d = point - self.position;
        let depth = d.dot(self.forward);
        assert!(depth > 0.0, "{point} is behind the camera");
        let u = focal * d.dot(right) / depth;
        let v = focal * d.dot(up) / depth;
        Vec2::new(u / (2.0 * self.aspect) + 0.5, 0.5 - v / 2.0)
    }

    /// The lines of a box's corner at the origin, 6 along X and Z and 3
    /// up, as drawn over this camera's photo.
    fn lines(&self, height: f32) -> Lines {
        let edge = |a: Vec3, b: Vec3| [self.photo(a), self.photo(b)];
        Lines {
            x: [
                edge(Vec3::ZERO, Vec3::new(6.0, 0.0, 0.0)),
                edge(Vec3::new(0.0, 3.0, 0.0), Vec3::new(6.0, 3.0, 0.0)),
            ],
            z: [
                edge(Vec3::ZERO, Vec3::new(0.0, 0.0, 6.0)),
                edge(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 3.0, 6.0)),
            ],
            origin: self.photo(Vec3::ZERO),
            height,
            aspect: self.aspect,
            turn: 0,
        }
    }
}

#[test]
fn the_lines_of_a_corner_give_back_the_camera_that_saw_it() {
    for shot in [
        Shot::new(
            Vec3::new(14.0, 5.0, 18.0),
            Vec3::new(2.0, 1.5, 2.0),
            50.0,
            1.5,
        ),
        Shot::new(
            Vec3::new(9.0, 2.0, 7.0),
            Vec3::new(1.0, 2.5, 1.0),
            70.0,
            4.0 / 3.0,
        ),
        Shot::new(
            Vec3::new(20.0, 12.0, 6.0),
            Vec3::new(1.0, 0.0, 3.0),
            35.0,
            16.0 / 9.0,
        ),
    ] {
        let lines = shot.lines(shot.position.y);
        // The lines alone leave which way round the axes go: one of the
        // quarter turns is the camera's.
        let matches: Vec<Match> = (0..4)
            .map(|turn| solve(&Lines { turn, ..lines }).expect("solved"))
            .collect();
        let found = matches
            .iter()
            .find(|m| m.position.distance(shot.position) < 0.05)
            .unwrap_or_else(|| panic!("no turn gives {}: {matches:?}", shot.position));
        assert!(found.forward.distance(shot.forward) < 1e-3, "{found:?}");
        assert!((found.field_of_view - shot.fov).abs() < 0.05, "{found:?}");
        assert!(found.roll.abs() < 0.05, "{found:?}");
        for m in &matches {
            assert!((m.position.y - shot.position.y).abs() < 1e-3);
            assert!((m.position.length() - shot.position.length()).abs() < 0.05);
        }
    }
}

#[test]
fn the_height_sets_the_scale() {
    let shot = Shot::new(
        Vec3::new(14.0, 5.0, 18.0),
        Vec3::new(2.0, 1.5, 2.0),
        50.0,
        1.5,
    );
    let lines = shot.lines(5.0);
    let near = solve(&lines).unwrap();
    let far = solve(&Lines {
        height: 10.0,
        ..lines
    })
    .unwrap();
    assert!(far.position.distance(near.position * 2.0) < 1e-3);
    assert!(far.forward.distance(near.forward) < 1e-5);
}

#[test]
fn lines_that_cant_be_a_corner_say_why() {
    let shot = Shot::new(
        Vec3::new(14.0, 5.0, 18.0),
        Vec3::new(2.0, 1.5, 2.0),
        50.0,
        1.5,
    );
    let lines = shot.lines(5.0);
    let v = Vec2::new;
    let parallel = Lines {
        x: [[v(0.1, 0.2), v(0.9, 0.2)], [v(0.1, 0.6), v(0.9, 0.6)]],
        ..lines
    };
    assert_eq!(solve(&parallel), Err(Problem::Parallel));
    // Both pairs meeting off to the same side.
    let same_side = Lines {
        z: lines.x,
        ..lines
    };
    assert_eq!(solve(&same_side), Err(Problem::NotSquare));
    let sky = Lines {
        origin: v(0.5, 0.0),
        ..lines
    };
    assert_eq!(solve(&sky), Err(Problem::OriginAboveHorizon));
    assert_eq!(
        solve(&Lines {
            height: 0.0,
            ..lines
        }),
        Err(Problem::NoHeight)
    );
}

#[test]
fn the_starting_lines_already_make_a_camera() {
    let m = solve(&Lines::starting(1.5, 4.6)).expect("the starting lines are solvable");
    assert!((m.position.y - 4.6).abs() < 1e-3);
    assert!(m.field_of_view > 10.0 && m.field_of_view < 120.0, "{m:?}");
}
