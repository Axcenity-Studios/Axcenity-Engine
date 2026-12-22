//! World building stage 4: a PlanRoof over any outline. The slopes of a
//! hip or gable roof are the outline's straight skeleton: every point of a
//! slope is as high as it is far in from its own wall, and the slopes
//! cover the whole outline once.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec2;

use crate::floor_plan::{Slope, gable_ends, slopes};
use crate::floor_plan_tests::{floor_plan, make, parts, square, wall};

fn outline(points: &[(f32, f32)]) -> Vec<Vec2> {
    points.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
}

fn rectangle() -> Vec<Vec2> {
    outline(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)])
}

fn l_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ])
}

fn u_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 20.0),
        (20.0, 20.0),
        (20.0, 8.0),
        (10.0, 8.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ])
}

fn t_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 8.0),
        (19.0, 8.0),
        (19.0, 24.0),
        (11.0, 24.0),
        (11.0, 8.0),
        (0.0, 8.0),
    ])
}

/// An odd shape: a slanted side and a notch.
fn odd_shape() -> Vec<Vec2> {
    outline(&[
        (0.0, 0.0),
        (26.0, 3.0),
        (24.0, 18.0),
        (15.0, 12.0),
        (9.0, 19.0),
        (-2.0, 14.0),
    ])
}

fn signed_area(triangle: &[(Vec2, f32); 3]) -> f32 {
    let [a, b, c] = triangle.map(|(p, _)| p);
    (b - a).perp_dot(c - a) / 2.0
}

/// Every corner of every slope is as far in from its own edge as it is
/// high; the sloping faces cover the outline once, all facing up.
fn check(outline: &[Vec2], speeds: &[f32], made: &[Slope]) {
    let n = outline.len();
    assert!(!made.is_empty());
    let mut covered = 0.0;
    for (triangle, edge) in made {
        let (a, b) = (outline[*edge], outline[(*edge + 1) % n]);
        let normal = (b - a).normalize().perp();
        for (p, t) in triangle {
            let inwards = (*p - a).dot(normal);
            assert!(
                (inwards - t * speeds[*edge]).abs() < 1e-2,
                "edge {edge}: {p} is {inwards} in at {t}"
            );
            assert!(*t >= -1e-4, "{t}");
        }
        let area = signed_area(triangle);
        assert!(area > -1e-3, "edge {edge}: {triangle:?} faces down");
        covered += area;
    }
    let whole = crate::building::area(outline) / 2.0;
    assert!(
        (covered - whole).abs() < whole * 1e-3,
        "{covered} of {whole}"
    );
}

fn highest(made: &[Slope]) -> f32 {
    made.iter()
        .flat_map(|(triangle, _)| triangle.iter().map(|(_, t)| *t))
        .fold(0.0, f32::max)
}

#[test]
fn a_hip_roof_on_a_rectangle_rises_to_a_ridge_down_its_middle() {
    let outline = rectangle();
    let made = slopes(&outline, &[1.0; 4]);
    check(&outline, &[1.0; 4], &made);
    assert!((highest(&made) - 5.0).abs() < 1e-3);
    // The ridge runs from 5 to 15 along the middle.
    let ridge: Vec<Vec2> = made
        .iter()
        .flat_map(|(triangle, _)| triangle.iter())
        .filter(|(_, t)| (*t - 5.0).abs() < 1e-3)
        .map(|(p, _)| *p)
        .collect();
    for p in &ridge {
        assert!((p.y - 5.0).abs() < 1e-3 && p.x > 4.99 && p.x < 15.01, "{p}");
    }
    assert!(ridge.iter().any(|p| (p.x - 5.0).abs() < 1e-3));
    assert!(ridge.iter().any(|p| (p.x - 15.0).abs() < 1e-3));
}

#[test]
fn hip_roofs_cover_l_t_u_and_odd_outlines() {
    for (name, outline, high) in [
        ("L", l_shape(), 5.0),
        ("T", t_shape(), 4.0),
        ("U", u_shape(), 5.0),
        ("odd", odd_shape(), 0.0),
    ] {
        let speeds = vec![1.0; outline.len()];
        let made = slopes(&outline, &speeds);
        check(&outline, &speeds, &made);
        if high > 0.0 {
            assert!(
                (highest(&made) - high).abs() < 1e-2,
                "{name}: {}",
                highest(&made)
            );
        }
    }
}

#[test]
fn a_gable_roof_stands_still_over_the_short_ends() {
    let outline = rectangle();
    let ends = gable_ends(&outline);
    assert_eq!(ends, [false, true, false, true]);
    let speeds: Vec<f32> = ends.iter().map(|&e| if e { 0.0 } else { 1.0 }).collect();
    let made = slopes(&outline, &speeds);
    check(&outline, &speeds, &made);
    // The ridge runs the whole length, end to end.
    let ridge: Vec<f32> = made
        .iter()
        .flat_map(|(triangle, _)| triangle.iter())
        .filter(|(_, t)| (*t - 5.0).abs() < 1e-3)
        .map(|(p, _)| p.x)
        .collect();
    assert!(ridge.iter().any(|x| x.abs() < 1e-3));
    assert!(ridge.iter().any(|x| (x - 20.0).abs() < 1e-3));
    // A square has two ends, opposite each other.
    let square = outline_of_square();
    assert_eq!(gable_ends(&square), [true, false, true, false]);
    // An L's two arm ends.
    assert_eq!(
        gable_ends(&l_shape()),
        [false, true, false, false, true, false]
    );
}

fn outline_of_square() -> Vec<Vec2> {
    outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)])
}

fn roof(world: &mut World, plan: InstanceId, shape: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: shape.to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

#[test]
fn every_roof_shape_stands_on_the_walls_and_reaches_past_them() {
    let rise = 30f32.to_radians().tan();
    // 20 x 20 to the walls' middles, 1 thick: 21 across outside; a shed
    // rises on past its high wall by the overhang.
    for (shape, top) in [
        ("Flat", 10.5),
        ("Shed", 10.0 + 22.0 * rise),
        ("Gable", 10.0 + 10.5 * rise),
        ("Hip", 10.0 + 10.5 * rise),
    ] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape);
        make(&mut world);
        let made = parts(&world, &[id]);
        assert!(made.iter().any(|(name, ..)| name == "Roof"), "{shape}");
        // Nothing lower than the eaves, an overhang (1) below the walls'
        // tops, nor higher than the ridge.
        let lowest = 10.0 - if shape == "Flat" { 0.0 } else { rise } - 0.6;
        for (name, center, ..) in &made {
            assert!(
                center.y > lowest && center.y < top + 0.5,
                "{shape} {name}: {center}"
            );
        }
        let highest = made.iter().map(|(_, c, ..)| c.y).fold(0.0, f32::max);
        // (A part's middle is half way up its slope at most.)
        assert!(
            highest > 10.0 + (top - 10.0) * 0.4,
            "{shape}: {highest} of {top}"
        );
        // Out past the walls by the overhang: a flat roof is one slab 23
        // across.
        let far = made
            .iter()
            .map(|(_, c, s, _)| {
                if shape == "Flat" {
                    c.x + s.x / 2.0
                } else {
                    c.x
                }
            })
            .fold(0.0, f32::max);
        let past = if shape == "Flat" { 21.49 } else { 20.5 };
        assert!(far > past, "{shape}: {far}");
        // Only gable and shed roofs fill their walls up.
        let filled = made.iter().any(|(name, ..)| name == "Gable");
        assert_eq!(filled, shape == "Gable" || shape == "Shed", "{shape}");
    }
}

#[test]
fn a_roof_follows_an_l_shaped_plan() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (from, to) in [
        ((0.0, 0.0), (20.0, 0.0)),
        ((20.0, 0.0), (20.0, 10.0)),
        ((20.0, 10.0), (10.0, 10.0)),
        ((10.0, 10.0), (10.0, 20.0)),
        ((10.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
        // An inside wall doesn't change the roof.
        ((0.0, 10.0), (10.0, 10.0)),
    ] {
        wall(&mut world, plan, from, to);
    }
    let id = roof(&mut world, plan, "Hip");
    make(&mut world);
    let made = parts(&world, &[id]);
    // Nothing over the L's missing corner.
    for (_, center, ..) in &made {
        assert!(!(center.x > 11.5 && center.z > 11.5), "{center}");
    }
    assert!(made.len() > 20, "{}", made.len());
}

#[test]
fn a_gable_roof_runs_on_past_its_ends_as_far_as_its_eaves() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let id = roof(&mut world, plan, "Gable");
    make(&mut world);
    let made = parts(&world, &[id]);
    let named = |name: &str| -> Vec<_> { made.iter().filter(|(n, ..)| n == name).collect() };
    // 21 across outside and an overhang of 1 all round: its slopes and
    // eaves cover 23 x 23 on the plan, 0.5 thick along the slope.
    let roof: f32 = named("Roof")
        .iter()
        .map(|(_, _, s, _)| s.x * s.y * s.z / 2.0)
        .sum();
    let expected = 0.5 * 23.0 * 23.0 / 30f32.to_radians().cos();
    assert!((roof - expected).abs() < 0.5, "{roof} of {expected}");
    // The walled-up ends stay over the walls (edges 0 and 2: z 0 and 20).
    for (_, center, ..) in named("Gable") {
        assert!(
            center.z.abs() < 0.01 || (center.z - 20.0).abs() < 0.01,
            "{center}"
        );
    }
}
