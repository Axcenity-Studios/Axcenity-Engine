use glam::Vec3;

use crate::road_shape::{OtherRoad, ShapeLimits, ShapeReason, check};

const LIMITS: ShapeLimits = ShapeLimits {
    steepest: 0.1,
    half: 6.0,
};

/// Points a unit apart from `from` along `way` for `length` units, rising
/// `slope` (rise over run).
fn straight(from: Vec3, way: Vec3, length: usize, slope: f32) -> Vec<Vec3> {
    (0..=length)
        .map(|i| from + way * i as f32 + Vec3::Y * slope * i as f32)
        .collect()
}

/// Points about a unit apart round a circle of `radius`, turning `turn`
/// degrees.
fn arc(radius: f32, turn: f32) -> Vec<Vec3> {
    let steps = (radius * turn.to_radians()).ceil() as usize;
    (0..=steps)
        .map(|i| {
            let a = turn.to_radians() * i as f32 / steps as f32;
            Vec3::new(radius * a.sin(), 0.0, radius * (1.0 - a.cos()))
        })
        .collect()
}

#[test]
fn a_gentle_straight_road_or_wide_bend_has_no_problems() {
    assert!(check(&straight(Vec3::ZERO, Vec3::X, 60, 0.05), &LIMITS, &[]).is_empty());
    assert!(check(&arc(20.0, 90.0), &LIMITS, &[]).is_empty());
}

#[test]
fn only_the_steep_stretch_is_marked_with_how_steep_it_is() {
    let mut line = straight(Vec3::ZERO, Vec3::X, 20, 0.0);
    let top = *line.last().unwrap();
    line.extend(straight(top, Vec3::X, 20, 0.2).into_iter().skip(1));
    let problems = check(&line, &LIMITS, &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    let steep = problems[0];
    let ShapeReason::Steep { slope, most } = steep.reason else {
        panic!("{steep:?}");
    };
    assert!((slope - 0.2).abs() < 1e-3 && most == 0.1);
    assert!(
        (18.0..=22.0).contains(&steep.from) && steep.to == 40.0,
        "{steep:?}"
    );
}

#[test]
fn a_bend_tighter_than_the_road_is_wide_is_marked() {
    let problems = check(&arc(4.0, 90.0), &LIMITS, &[]);
    assert!(
        problems.iter().any(|p| matches!(
            p.reason,
            ShapeReason::Tight { radius, least } if radius < 4.5 && least == 7.0
        )),
        "{problems:?}"
    );
    // Wide enough for a narrow path.
    let path = ShapeLimits {
        half: 1.5,
        ..LIMITS
    };
    assert!(check(&arc(4.0, 90.0), &path, &[]).is_empty());
}

#[test]
fn a_line_crossing_itself_is_marked_at_both_stretches_but_a_ring_is_not() {
    // Out along X, back across it at a slant.
    let line = vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(40.0, 0.0, 0.0),
        Vec3::new(40.0, 0.0, 30.0),
        Vec3::new(20.0, 0.0, -20.0),
    ];
    let crossing = check(
        &line,
        &ShapeLimits {
            half: 0.5,
            ..LIMITS
        },
        &[],
    )
    .into_iter()
    .filter(|p| p.reason == ShapeReason::CrossesItself)
    .count();
    assert_eq!(crossing, 2);
    let mut ring = arc(30.0, 360.0);
    *ring.last_mut().unwrap() = ring[0];
    assert!(check(&ring, &LIMITS, &[]).is_empty());
}

#[test]
fn running_along_inside_another_road_is_marked_but_crossing_it_is_not() {
    let other = straight(Vec3::new(-50.0, 0.0, 0.0), Vec3::X, 100, 0.0);
    let roads = [OtherRoad {
        line: &other,
        half: 6.0,
    }];
    let along = straight(Vec3::new(-20.0, 0.0, 2.0), Vec3::X, 40, 0.0);
    let problems = check(&along, &LIMITS, &roads);
    assert!(
        problems.iter().any(|p| p.reason == ShapeReason::RunsAlong),
        "{problems:?}"
    );
    let across = straight(Vec3::new(0.0, 0.0, -30.0), Vec3::Z, 60, 0.0);
    assert!(check(&across, &LIMITS, &roads).is_empty());
    // A road that ends on the other one, as a side road does, is fine.
    let into = straight(Vec3::new(0.0, 0.0, -30.0), Vec3::Z, 30, 0.0);
    assert!(check(&into, &LIMITS, &roads).is_empty());
}

#[test]
fn a_road_too_close_over_another_is_marked_but_one_high_enough_passes_over() {
    use crate::road_shape::PASS_OVER;
    let other = straight(Vec3::new(-50.0, 0.0, 0.0), Vec3::X, 100, 0.0);
    let roads = [OtherRoad {
        line: &other,
        half: 6.0,
    }];
    // Across it 8 units up: too far to meet it, too close to pass over.
    let low = straight(Vec3::new(0.0, 8.0, -30.0), Vec3::Z, 60, 0.0);
    let problems = check(&low, &LIMITS, &roads);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(
        problems[0].reason,
        ShapeReason::Clearance {
            have: 8.0,
            need: PASS_OVER
        }
    );
    assert!(problems[0].from < 30.0 && problems[0].to > 30.0);
    // Along over it that low too, once.
    let over = straight(Vec3::new(-20.0, 8.0, 2.0), Vec3::X, 40, 0.0);
    let problems = check(&over, &LIMITS, &roads);
    assert!(
        problems
            .iter()
            .all(|p| matches!(p.reason, ShapeReason::Clearance { .. })),
        "{problems:?}"
    );
    assert_eq!(problems.len(), 1, "{problems:?}");
    // High enough over it, across or along it (a road on top of
    // another), it passes.
    let high = PASS_OVER + 1.0;
    let across = straight(Vec3::new(0.0, high, -30.0), Vec3::Z, 60, 0.0);
    assert!(check(&across, &LIMITS, &roads).is_empty());
    let along = straight(Vec3::new(-20.0, high, 2.0), Vec3::X, 40, 0.0);
    assert!(check(&along, &LIMITS, &roads).is_empty());
    // Slanting over it high up isn't a shallow meeting either.
    let way = Vec3::new(1.0, 0.0, 0.2).normalize();
    let slant = straight(Vec3::new(-40.0, high, -8.0), way, 80, 0.0);
    assert!(check(&slant, &LIMITS, &roads).is_empty());
}

#[test]
fn a_ramp_looping_over_itself_high_enough_does_not_cross_itself() {
    use crate::road_shape::PASS_OVER;
    // Out along X, round and back square across its first leg, climbing
    // all the way (`climb` a unit along): 200 units on by the crossing.
    let path = |climb: f32| -> Vec<Vec3> {
        let corners = [
            Vec3::new(-50.0, 0.0, 0.0),
            Vec3::new(50.0, 0.0, 0.0),
            Vec3::new(50.0, 0.0, 50.0),
            Vec3::new(0.0, 0.0, 50.0),
            Vec3::new(0.0, 0.0, -50.0),
        ];
        let mut along = 0.0;
        let mut line = vec![corners[0]];
        for pair in corners.windows(2) {
            let length = pair[0].distance(pair[1]);
            for k in 1..=length as usize {
                let p = pair[0].lerp(pair[1], k as f32 / length);
                line.push(p + Vec3::Y * climb * (along + k as f32));
            }
            along += length;
        }
        line
    };
    let limits = ShapeLimits {
        steepest: 1.0,
        half: 0.5,
    };
    let crossings = |line: &[Vec3]| -> Vec<ShapeReason> {
        check(line, &limits, &[])
            .into_iter()
            .map(|p| p.reason)
            .filter(|r| {
                matches!(
                    r,
                    ShapeReason::CrossesItself | ShapeReason::Clearance { .. }
                )
            })
            .collect()
    };
    // Flat, it runs into itself; a little over, too close; high enough
    // over, it passes.
    let flat = crossings(&path(0.0));
    assert!(
        !flat.is_empty() && flat.iter().all(|r| *r == ShapeReason::CrossesItself),
        "{flat:?}"
    );
    let low = crossings(&path(8.0 / 200.0));
    assert!(
        !low.is_empty()
            && low
                .iter()
                .all(|r| matches!(r, ShapeReason::Clearance { .. })),
        "{low:?}"
    );
    assert!(crossings(&path((PASS_OVER + 1.0) / 200.0)).is_empty());
}

#[test]
fn meeting_another_road_at_a_shallow_angle_is_marked_but_a_square_meeting_is_not() {
    let other = straight(Vec3::new(-50.0, 0.0, 0.0), Vec3::X, 100, 0.0);
    let roads = [OtherRoad {
        line: &other,
        half: 6.0,
    }];
    let narrow = ShapeLimits {
        half: 1.0,
        ..LIMITS
    };
    // Crossing at about 11°.
    let way = Vec3::new(1.0, 0.0, 0.2).normalize();
    let slant = straight(Vec3::new(-40.0, 0.0, -8.0), way, 80, 0.0);
    let problems = check(&slant, &narrow, &roads);
    assert!(
        problems.iter().any(|p| matches!(
            p.reason,
            ShapeReason::SharpMeeting { angle, least } if (angle - 11.3).abs() < 0.5 && least == 20.0
        )),
        "{problems:?}"
    );
    // Ending on it at the same slant.
    let into = straight(Vec3::new(-40.0, 0.0, -8.0), way, 40, 0.0);
    assert!(
        check(&into, &narrow, &roads)
            .iter()
            .any(|p| matches!(p.reason, ShapeReason::SharpMeeting { .. }))
    );
    // Square across, or ending on it, is fine.
    let across = straight(Vec3::new(0.0, 0.0, -30.0), Vec3::Z, 60, 0.0);
    assert!(check(&across, &narrow, &roads).is_empty());
    // Carrying on from its end, nearly straight, joins it.
    let on = straight(Vec3::new(50.0, 0.0, 0.0), way, 30, 0.0);
    assert!(check(&on, &narrow, &roads).is_empty());
}
