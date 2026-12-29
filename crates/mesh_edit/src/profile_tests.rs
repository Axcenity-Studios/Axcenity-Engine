//! Sketch profiles: outlines, holes and extruded solids.

use axcenity_core::spline::TangentMode;
use glam::DVec2;

use crate::profile::{
    Extrusion, PathPoint, Shape, TOLERANCE, arrange, extrude, outline, signed_area,
};

fn rectangle(center: (f64, f64), size: (f64, f64)) -> Shape {
    Shape::Rectangle {
        center: DVec2::new(center.0, center.1),
        size: DVec2::new(size.0, size.1),
        corner_radius: 0.0,
        rotation: 0.0,
    }
}

fn up(distance: f64) -> Extrusion {
    Extrusion {
        bottom: 0.0,
        top: distance,
        taper: 0.0,
        tile: 8.0,
        ..Extrusion::default()
    }
}

/// Every edge used once each way: the solid is closed.
fn closed(indices: &[u32], positions: &[[f32; 3]]) -> bool {
    use std::collections::HashMap;
    let key = |i: u32| positions[i as usize].map(|v| (v * 1e4).round() as i64);
    let mut count: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
    for t in indices.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
            *count.entry((a, b)).or_default() += 1;
            *count.entry((b, a)).or_default() -= 1;
        }
    }
    count.values().all(|&n| n == 0)
}

#[test]
fn a_box_extruded_from_a_rectangle_is_closed_with_its_volume() {
    let sides = arrange(vec![outline(&rectangle((0.0, 0.0), (4.0, 2.0)))]);
    let body = extrude(&sides, &up(3.0)).unwrap();
    assert!((body.volume() - 24.0).abs() < 1e-4, "{}", body.volume());
    assert!(closed(&body.indices, &body.positions));
    // One convex piece: the whole box.
    assert_eq!(body.pieces.len(), 1);
    assert_eq!(body.pieces[0].len(), 8);
    // Top faces up, bottom down, sides outward.
    let ys: Vec<f32> = body.positions.iter().map(|p| p[1]).collect();
    assert!(ys.iter().all(|&y| y == 0.0 || y == 3.0));
}

#[test]
fn a_circle_stays_within_the_tolerance_of_its_radius() {
    let points = outline(&Shape::Circle {
        center: DVec2::ZERO,
        radius: 5.0,
    });
    assert!(signed_area(&points) > 0.0);
    for (i, p) in points.iter().enumerate() {
        assert!((p.length() - 5.0).abs() < 1e-9);
        let q = points[(i + 1) % points.len()];
        // The chord's middle is no further in than the tolerance.
        assert!(5.0 - ((*p + q) / 2.0).length() <= TOLERANCE + 1e-9);
    }
    let area = signed_area(&points);
    assert!((area - std::f64::consts::PI * 25.0).abs() / (std::f64::consts::PI * 25.0) < 0.01);
}

#[test]
fn a_circle_inside_a_rectangle_is_a_hole_through_the_solid() {
    let hole = Shape::Circle {
        center: DVec2::ZERO,
        radius: 1.0,
    };
    let sides = arrange(vec![
        outline(&rectangle((0.0, 0.0), (6.0, 6.0))),
        outline(&hole),
    ]);
    assert!(signed_area(&sides[0]) > 0.0);
    assert!(
        signed_area(&sides[1]) < 0.0,
        "the circle is turned into a hole"
    );
    let body = extrude(&sides, &up(2.0)).unwrap();
    let hole_area = -signed_area(&sides[1]);
    let expected = (36.0 - hole_area) * 2.0;
    assert!(
        (body.volume() - expected).abs() < 1e-3,
        "{} vs {expected}",
        body.volume()
    );
    assert!(closed(&body.indices, &body.positions));
    // No collision piece covers the hole's middle.
    for piece in &body.pieces {
        let flat: Vec<DVec2> = piece
            .iter()
            .filter(|p| p[1] == 0.0)
            .map(|p| DVec2::new(p[0].into(), p[2].into()))
            .collect();
        assert!(!crate::profile::contains(&flat, DVec2::new(0.0, 0.0)));
    }
    // An island in the hole is solid again.
    let island = Shape::Circle {
        center: DVec2::ZERO,
        radius: 0.5,
    };
    let sides = arrange(vec![
        outline(&rectangle((0.0, 0.0), (6.0, 6.0))),
        outline(&hole),
        outline(&island),
    ]);
    assert!(signed_area(&sides[2]) > 0.0);
}

#[test]
fn a_path_keeps_its_sharp_corners_and_bends_its_bezier_stretches() {
    let corner = |x, y| PathPoint::corner(DVec2::new(x, y));
    // A D shape: straight back, the front bowed out by Free handles.
    let mut bow = corner(4.0, 2.0);
    bow.mode = TangentMode::Free;
    bow.in_tangent = DVec2::new(0.0, -1.5);
    bow.out_tangent = DVec2::new(0.0, 1.5);
    let points = outline(&Shape::Path(vec![
        corner(0.0, 0.0),
        corner(2.0, 0.0),
        bow,
        corner(2.0, 4.0),
        corner(0.0, 4.0),
    ]));
    for kept in [(0.0, 0.0), (2.0, 0.0), (4.0, 2.0), (2.0, 4.0), (0.0, 4.0)] {
        let kept = DVec2::new(kept.0, kept.1);
        assert!(
            points.iter().any(|p| p.distance(kept) < 1e-6),
            "{kept} kept"
        );
    }
    // The curved stretches were cut into steps; the straight ones not.
    assert!(points.len() > 8, "{}", points.len());
    let sides = arrange(vec![points]);
    let body = extrude(&sides, &up(1.0)).unwrap();
    assert!(closed(&body.indices, &body.positions));
    assert!(body.volume() > 8.0 + 2.0, "bowed past the triangle");
}

#[test]
fn a_rounded_rectangle_and_a_slot_have_the_areas_of_their_shapes() {
    let rounded = outline(&Shape::Rectangle {
        center: DVec2::ZERO,
        size: DVec2::new(4.0, 2.0),
        corner_radius: 0.5,
        rotation: 30.0,
    });
    let expected = 8.0 - (4.0 - std::f64::consts::PI) * 0.25;
    let area = signed_area(&rounded);
    // The chords cut a little off each round corner.
    assert!(
        (area - expected).abs() < 0.01 * expected,
        "{area} vs {expected}"
    );
    let slot = outline(&Shape::Slot {
        center: DVec2::ZERO,
        length: 6.0,
        width: 2.0,
        rotation: 0.0,
    });
    let expected = 4.0 * 2.0 + std::f64::consts::PI;
    let area = signed_area(&slot);
    assert!(
        (area - expected).abs() < 0.01 * expected,
        "{area} vs {expected}"
    );
}

#[test]
fn a_tapered_symmetric_extrude_shrinks_toward_both_ends() {
    let sides = arrange(vec![outline(&rectangle((0.0, 0.0), (4.0, 4.0)))]);
    let body = extrude(
        &sides,
        &Extrusion {
            bottom: -1.0,
            top: 1.0,
            taper: 20.0,
            tile: 8.0,
            ..Extrusion::default()
        },
    )
    .unwrap();
    assert!(closed(&body.indices, &body.positions));
    let widest = body
        .positions
        .iter()
        .filter(|p| p[1] == 1.0)
        .map(|p| p[0].abs())
        .fold(0.0f32, f32::max);
    let lean = 20f32.to_radians().tan();
    assert!((widest - (2.0 - lean)).abs() < 1e-4, "{widest}");
    assert!(body.volume() < 32.0 && body.volume() > 20.0);
}

#[test]
fn a_taper_that_turns_the_shape_inside_out_is_refused() {
    let sides = arrange(vec![outline(&rectangle((0.0, 0.0), (2.0, 2.0)))]);
    let refused = extrude(
        &sides,
        &Extrusion {
            bottom: 0.0,
            top: 10.0,
            taper: 30.0,
            tile: 8.0,
            ..Extrusion::default()
        },
    );
    assert!(refused.unwrap_err().contains("inside out"));
    assert!(extrude(&sides, &up(0.0)).is_err());
    assert!(extrude(&[], &up(1.0)).is_err());
}

#[test]
fn an_l_shape_collides_as_two_convex_pieces() {
    let corner = |x, y| PathPoint::corner(DVec2::new(x, y));
    let sides = arrange(vec![outline(&Shape::Path(vec![
        corner(0.0, 0.0),
        corner(4.0, 0.0),
        corner(4.0, 1.0),
        corner(1.0, 1.0),
        corner(1.0, 4.0),
        corner(0.0, 4.0),
    ]))]);
    let body = extrude(&sides, &up(1.0)).unwrap();
    assert_eq!(body.pieces.len(), 2);
    assert!((body.volume() - 7.0).abs() < 1e-5);
}

#[test]
fn a_drill_is_a_closed_solid_as_big_as_its_hole() {
    use crate::profile::{DRILL_LIFT, HoleKind, body_mesh, hole_section, revolve};
    let simple = revolve(&hole_section(2.0, 3.0, HoleKind::Simple), 8.0).unwrap();
    assert!(closed(&simple.indices, &simple.positions));
    // Within the polygon's shortfall at the flattening tolerance.
    let want = std::f64::consts::PI * (3.0 + DRILL_LIFT);
    assert!(
        (simple.volume() - want).abs() / want < 0.02,
        "{}",
        simple.volume()
    );
    assert!(body_mesh(&simple, glam::Vec3::ZERO, glam::Quat::IDENTITY).is_clean_solid());
    // A counterbore adds its wider step; a countersink its cone.
    let bored = HoleKind::Counterbore {
        diameter: 4.0,
        depth: 1.0,
    };
    let bored = revolve(&hole_section(2.0, 3.0, bored), 8.0).unwrap();
    assert!(closed(&bored.indices, &bored.positions));
    let step = std::f64::consts::PI * (4.0 - 1.0) * (1.0 + DRILL_LIFT);
    assert!((bored.volume() - (want + step)).abs() / (want + step) < 0.02);
    let sunk = HoleKind::Countersink {
        diameter: 4.0,
        angle: 90.0,
    };
    let sunk = revolve(&hole_section(2.0, 3.0, sunk), 8.0).unwrap();
    assert!(closed(&sunk.indices, &sunk.positions));
    assert!(sunk.volume() > want && sunk.volume() < want + step);
}

#[test]
fn a_hole_cut_into_a_plate_takes_its_drill_out() {
    use crate::profile::{HoleKind, body_mesh, cut, hole_section, revolve};
    use glam::{Quat, Vec3};
    let plate = extrude(
        &arrange(vec![outline(&rectangle((0.0, 0.0), (4.0, 4.0)))]),
        &up(2.0),
    )
    .unwrap();
    // Drilled 1 deep from the top, at (1, 0) on the plate.
    let drill = revolve(&hole_section(1.0, 1.0, HoleKind::Simple), 8.0).unwrap();
    let tool = body_mesh(&drill, Vec3::new(1.0, 2.0, 0.0), Quat::IDENTITY);
    let origin = Vec3::new(10.0, 0.0, 0.0);
    // Placed away from the tool: nothing to cut.
    assert_eq!(
        cut(
            &plate,
            origin,
            Quat::IDENTITY,
            std::slice::from_ref(&tool),
            8.0
        ),
        Ok(None)
    );
    let cut_plate = cut(&plate, Vec3::ZERO, Quat::IDENTITY, &[tool], 8.0)
        .unwrap()
        .expect("the drill reaches it");
    assert!(closed(&cut_plate.indices, &cut_plate.positions));
    let want = 32.0 - std::f64::consts::PI * 0.25;
    assert!(
        (cut_plate.volume() - want).abs() < 0.05,
        "{}",
        cut_plate.volume()
    );
    assert!(cut_plate.pieces.is_empty());
}

fn square_profile(side: f64) -> Vec<DVec2> {
    let h = side / 2.0;
    [(-h, -h), (h, -h), (h, h), (-h, h)]
        .map(|(x, y)| DVec2::new(x, y))
        .to_vec()
}

#[test]
fn a_square_swept_along_a_straight_line_is_a_closed_bar_of_its_volume() {
    use crate::profile::{Sweep, sweep};
    use glam::DVec3;
    let path = [DVec3::ZERO, DVec3::new(10.0, 0.0, 0.0)];
    let body = sweep(&square_profile(0.5), &path, &Sweep::default()).unwrap();
    assert!(closed(&body.indices, &body.positions));
    assert!(
        (body.volume() - 0.25 * 10.0).abs() < 1e-4,
        "{}",
        body.volume()
    );
    // The profile's Y is up and its X to the path's right (+Z walking +X).
    let high = body.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!((high - 0.25).abs() < 1e-5);
    assert_eq!(
        body.pieces.len(),
        1,
        "a convex profile is one piece a stretch"
    );
}

#[test]
fn a_handrail_round_an_l_landing_is_one_closed_mesh_with_no_gaps() {
    use crate::profile::{Joins, Moulding, Sweep, body_mesh, outline, sweep};
    use glam::DVec3;
    // Up a flight, along a landing, round its corner and up the next.
    let path = [
        DVec3::new(0.0, 3.0, 0.0),
        DVec3::new(8.0, 8.0, 0.0),
        DVec3::new(11.0, 8.0, 0.0),
        DVec3::new(11.0, 8.0, 3.0),
        DVec3::new(11.0, 13.0, 11.0),
    ];
    let profile = outline(&Moulding::HandrailRound.shape());
    for joins in [Joins::Mitre, Joins::Round { radius: 0.6 }] {
        let how = Sweep {
            joins,
            ..Sweep::default()
        };
        let body = sweep(&profile, &path, &how).unwrap();
        assert!(closed(&body.indices, &body.positions), "{joins:?}");
        let mesh = body_mesh(&body, glam::Vec3::ZERO, glam::Quat::IDENTITY);
        assert_eq!(mesh.open_edges(), 0, "{joins:?}");
        assert!(body.volume() > 0.0, "it faces out");
        // About the rail's cross-section times its length (a little less
        // with round joins, which cut the corners).
        let length: f64 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let area = crate::profile::signed_area(&profile);
        let expected = area * length;
        let slack = if joins == Joins::Mitre { 0.01 } else { 0.08 };
        assert!(
            (body.volume() - expected).abs() < expected * slack,
            "{joins:?}: {} against {expected}",
            body.volume()
        );
    }
}

#[test]
fn a_baseboard_round_a_room_is_a_ring_and_flips_to_the_other_side() {
    use crate::profile::{Moulding, Sweep, outline, signed_area, sweep};
    use glam::DVec3;
    // Round a 10 × 6 room with the walls on the path's left and the room
    // on its right (walking +X, the right is +Z).
    let room = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(10.0, 0.0, 0.0),
        DVec3::new(10.0, 0.0, 6.0),
        DVec3::new(0.0, 0.0, 6.0),
    ];
    let profile = outline(&Moulding::Baseboard.shape());
    let area = signed_area(&profile);
    let how = Sweep {
        closed: true,
        ..Sweep::default()
    };
    let inside = sweep(&profile, &room, &how).unwrap();
    assert!(closed(&inside.indices, &inside.positions));
    let within = |body: &crate::profile::Body| {
        body.positions
            .iter()
            .all(|p| (-1e-4..=10.0001).contains(&p[0]) && (-1e-4..=6.0001).contains(&p[2]))
    };
    assert!(within(&inside), "it stands into the room");
    // Its volume: the cross-section along the room's inner outline.
    let inner = 2.0 * ((10.0 - 0.15) + (6.0 - 0.15));
    assert!(inside.volume() > area * inner * 0.97 && inside.volume() < area * 32.0);
    let outside = sweep(&profile, &room, &Sweep { flip: true, ..how }).unwrap();
    assert!(!within(&outside), "flipped, it stands out of the walls");
    assert!(outside.volume() > 0.0);
}

#[test]
fn a_profile_set_off_the_path_keeps_its_texture_unstretched_round_a_bend() {
    use crate::profile::{Sweep, sweep};
    use glam::DVec3;
    // A sidewalk 2 wide, 6 to 8 off a road's centre, round a quarter
    // circle of radius 20 bending either way: its middle line has a
    // radius of 27 or 13.
    let walk = [
        DVec2::new(6.0, 0.0),
        DVec2::new(8.0, 0.0),
        DVec2::new(8.0, 0.5),
        DVec2::new(6.0, 0.5),
    ];
    for bend in [1.0, -1.0] {
        let road: Vec<DVec3> = (0..=32)
            .map(|k| {
                let a = std::f64::consts::FRAC_PI_2 * k as f64 / 32.0;
                DVec3::new(20.0 * a.sin(), 0.0, bend * 20.0 * (1.0 - a.cos()))
            })
            .collect();
        let body = sweep(&walk, &road, &Sweep::default()).unwrap();
        let tile = Sweep::default().tile;
        for t in body.indices.chunks_exact(3) {
            let p =
                [t[0], t[1], t[2]].map(|k| DVec3::from(body.positions[k as usize].map(f64::from)));
            let uv = [t[0], t[1], t[2]].map(|k| DVec2::from(body.uvs[k as usize].map(f64::from)));
            if body.normals[t[0] as usize][1] < 0.99 {
                continue;
            }
            // Units the picture's U covers here, from the triangle's
            // corners: dP/dU.
            let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
            let (d1, d2) = (uv[1] - uv[0], uv[2] - uv[0]);
            let per_u = (e1 * d2.y - e2 * d1.y) / (d1.x * d2.y - d2.x * d1.y);
            // At most a half width over the middle's radius off: 1 / 13.
            let stretch = per_u.length() / tile;
            assert!((stretch - 1.0).abs() < 0.08, "bending {bend}: {stretch}");
        }
    }
}

#[test]
fn every_built_in_moulding_is_a_closed_profile_that_sweeps() {
    use crate::profile::{Moulding, Sweep, outline, signed_area, sweep};
    use glam::DVec3;
    let path = [
        DVec3::ZERO,
        DVec3::new(5.0, 0.0, 0.0),
        DVec3::new(5.0, 0.0, -5.0),
    ];
    for moulding in Moulding::ALL {
        assert_eq!(Moulding::from_name(moulding.name()), Some(moulding));
        let profile = outline(&moulding.shape());
        assert!(signed_area(&profile) > 0.0, "{moulding:?} has an area");
        let body = sweep(&profile, &path, &Sweep::default()).unwrap();
        assert!(closed(&body.indices, &body.positions), "{moulding:?}");
        assert!(body.volume() > 0.0, "{moulding:?} faces out");
        assert!(!body.pieces.is_empty(), "{moulding:?} collides");
    }
}

#[test]
fn a_path_that_doubles_back_is_refused() {
    use crate::profile::{Sweep, sweep};
    use glam::DVec3;
    let path = [
        DVec3::ZERO,
        DVec3::new(5.0, 0.0, 0.0),
        DVec3::new(0.0, 0.0, 0.1),
    ];
    let why = sweep(&square_profile(0.5), &path, &Sweep::default()).unwrap_err();
    assert!(why.contains("turns back"), "{why}");
    assert!(sweep(&square_profile(0.5), &[DVec3::ZERO], &Sweep::default()).is_err());
}

#[test]
fn a_spline_s_stretches_flatten_keeping_straight_ones_exact() {
    use crate::profile::flatten;
    use glam::DVec3;
    let a = DVec3::ZERO;
    let b = DVec3::new(6.0, 0.0, 0.0);
    let straight = [a, a + (b - a) / 3.0, b - (b - a) / 3.0, b];
    let c = DVec3::new(6.0, 0.0, 6.0);
    let bent = [
        b,
        b + DVec3::new(3.0, 0.0, 0.0),
        c + DVec3::new(0.0, 0.0, -3.0),
        c,
    ];
    let points = flatten(&[straight, bent]);
    assert_eq!(points[0], a);
    assert_eq!(
        points[1], b,
        "a straight stretch has no points between its ends"
    );
    assert_eq!(*points.last().unwrap(), c);
    assert!(points.len() > 4, "a curve has steps");
}

#[test]
fn a_rectangle_revolved_round_an_axis_is_a_closed_ring_of_its_volume() {
    use crate::profile::revolve_outline;
    // A 1 × 2 rectangle 2 to 3 out from the plane's Y axis: a ring.
    let shape = outline(&rectangle((2.5, 0.0), (1.0, 2.0)));
    let body = revolve_outline(&shape, DVec2::ZERO, DVec2::Y, 360.0, 8.0).unwrap();
    assert!(closed(&body.indices, &body.positions));
    let expected = std::f64::consts::PI * (9.0 - 4.0) * 2.0;
    assert!(
        (body.volume() - expected).abs() < expected * 0.02,
        "{} against {expected}",
        body.volume()
    );
    // Round the plane's Y axis (world Z): it reaches 3 up and down.
    let high = body.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let low = body.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!(high > 2.9 && low < -2.9, "{low} to {high}");
    let deep = body
        .positions
        .iter()
        .map(|p| p[2].abs())
        .fold(0.0, f32::max);
    assert!(
        (deep - 1.0).abs() < 1e-4,
        "it stays its own height along the axis"
    );
}

#[test]
fn a_part_way_revolve_is_capped_on_its_axis_and_rises_off_the_plane() {
    use crate::profile::revolve_outline;
    let shape = outline(&rectangle((2.5, 0.0), (1.0, 2.0)));
    let body = revolve_outline(&shape, DVec2::ZERO, DVec2::Y, 90.0, 8.0).unwrap();
    assert!(closed(&body.indices, &body.positions));
    let expected = std::f64::consts::PI * (9.0 - 4.0) * 2.0 / 4.0;
    assert!(
        (body.volume() - expected).abs() < expected * 0.03,
        "{} against {expected}",
        body.volume()
    );
    // It starts on the plane (Y 0) and turns up off it, never below.
    let low = body.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let high = body.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(low > -1e-4 && high > 2.9, "{low} to {high}");
    // Its end is on the plane through the axis straight up.
    let ended = body.positions.iter().filter(|p| p[0].abs() < 1e-4).count();
    assert!(ended >= 4, "the end cap stands on the axis plane");
    assert!(
        revolve_outline(&shape, DVec2::new(2.5, 0.0), DVec2::Y, 360.0, 8.0)
            .unwrap_err()
            .contains("crosses")
    );
}

#[test]
fn a_sweeps_ends_can_be_cut_at_an_angle() {
    use crate::profile::{Sweep, sweep};
    use glam::DVec3;
    let path = [DVec3::ZERO, DVec3::new(10.0, 0.0, 0.0)];
    let slant = DVec3::new(1.0, 0.0, 1.0);
    let how = Sweep {
        ends: Some([slant, slant]),
        ..Sweep::default()
    };
    let body = sweep(&square_profile(1.0), &path, &how).unwrap();
    assert!(closed(&body.indices, &body.positions));
    // Both ends cut on the same slant: a parallelogram bar, same volume.
    assert!((body.volume() - 10.0).abs() < 1e-3, "{}", body.volume());
    let far = body.positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!((far - 10.5).abs() < 1e-4, "{far}");
}

#[test]
fn a_loft_from_a_square_up_to_a_circle_is_closed_between_them() {
    use crate::profile::loft;
    use glam::DVec3;
    let lift = |shape: &Shape, y: f64| -> Vec<DVec3> {
        outline(shape)
            .into_iter()
            .map(|p| DVec3::new(p.x, y, p.y))
            .collect()
    };
    let square = lift(&rectangle((0.0, 0.0), (4.0, 4.0)), 0.0);
    let circle = lift(
        &Shape::Circle {
            center: DVec2::ZERO,
            radius: 1.0,
        },
        6.0,
    );
    let body = loft(&[square.clone(), circle], 8.0).unwrap();
    assert!(closed(&body.indices, &body.positions));
    // Between the square's 16 × 6 and the circle's π × 6.
    assert!(
        body.volume() > std::f64::consts::PI * 6.0 && body.volume() < 96.0,
        "{}",
        body.volume()
    );
    // A loft between two equal squares is a box, however each is wound.
    let mut top = lift(&rectangle((0.0, 0.0), (4.0, 4.0)), 2.0);
    top.reverse();
    let block = loft(&[square, top], 8.0).unwrap();
    assert!(closed(&block.indices, &block.positions));
    assert!((block.volume() - 32.0).abs() < 1e-6, "{}", block.volume());
    assert!(loft(&[lift(&rectangle((0.0, 0.0), (1.0, 1.0)), 0.0)], 8.0).is_err());
}

#[test]
fn an_offset_keeps_each_side_parallel_and_the_set_distance_off() {
    let square = vec![
        DVec2::new(0.0, 0.0),
        DVec2::new(4.0, 0.0),
        DVec2::new(4.0, 4.0),
        DVec2::new(0.0, 4.0),
    ];
    let near = |a: &[DVec2], b: &[DVec2]| {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.distance(*q) < 1e-9)
    };
    let inset = crate::profile::offset(&square, -1.0);
    let wanted = [
        DVec2::new(1.0, 1.0),
        DVec2::new(3.0, 1.0),
        DVec2::new(3.0, 3.0),
        DVec2::new(1.0, 3.0),
    ];
    assert!(near(&inset, &wanted), "{inset:?}");
    // Clockwise in, anticlockwise out; outward grows it.
    let mut clockwise = square.clone();
    clockwise.reverse();
    let grown = crate::profile::offset(&clockwise, 0.5);
    assert!((signed_area(&grown) - 25.0).abs() < 1e-9);
    // In further than half its width, nothing is left.
    assert!(crate::profile::offset(&square, -2.5).is_empty());
    // An L: its inside corner moves out of the way too.
    let l = vec![
        DVec2::new(0.0, 0.0),
        DVec2::new(4.0, 0.0),
        DVec2::new(4.0, 2.0),
        DVec2::new(2.0, 2.0),
        DVec2::new(2.0, 4.0),
        DVec2::new(0.0, 4.0),
    ];
    let thin = crate::profile::offset(&l, -0.5);
    assert_eq!(thin.len(), 6);
    assert!(
        thin.iter().any(|p| p.distance(DVec2::new(1.5, 1.5)) < 1e-9),
        "{thin:?}"
    );
    assert!((signed_area(&thin) - (3.0 * 1.0 + 1.0 * 2.0)).abs() < 1e-9);
}

#[test]
fn an_extrudes_faces_show_their_pictures_upright_and_unmirrored() {
    let sides = arrange(vec![outline(&rectangle((0.0, 0.0), (4.0, 2.0)))]);
    let body = extrude(&sides, &up(3.0)).unwrap();
    for t in body.indices.chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|k| glam::Vec3::from(body.positions[k as usize]));
        let uv = [t[0], t[1], t[2]].map(|k| glam::Vec2::from(body.uvs[k as usize]));
        let facing = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        // Anticlockwise from outside, a picture's U (right) and V (down)
        // turn the other way round.
        let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
        assert!(area < 0.0, "{facing}: mirrored");
        if facing.y.abs() < 0.5 {
            // Down the picture is down the wall.
            let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
            let (d1, d2) = (uv[1] - uv[0], uv[2] - uv[0]);
            let down = (e2 * d1.x - e1 * d2.x) / (d1.x * d2.y - d2.x * d1.y);
            assert!(down.normalize().y < -0.99, "{facing}: {down}");
        }
    }
}

/// A rounded square `size` across, its corners `radius` round in 8 steps
/// each, anticlockwise.
fn rounded_square(size: f64, radius: f64) -> Vec<DVec2> {
    let h = size / 2.0 - radius;
    let mut points = Vec::new();
    for (k, (x, y)) in [(h, h), (-h, h), (-h, -h), (h, -h)].into_iter().enumerate() {
        for step in 0..=8 {
            let a = (90.0 * k as f64 + 90.0 * f64::from(step) / 8.0).to_radians();
            points.push(DVec2::new(x + radius * a.cos(), y + radius * a.sin()));
        }
    }
    points
}

#[test]
fn a_rounded_edge_round_a_narrow_frame_leaves_its_top_flat_and_unbroken() {
    use crate::profile::Edge;
    // A frame 1.5 wide round a rounded hole, its top edges rounded 0.4:
    // the flat top between the roundings is narrow next to the corners'
    // point spacing, which turned the plane's own triangles over.
    let sides = arrange(vec![rounded_square(17.4, 1.4), rounded_square(14.4, 0.5)]);
    let frame = Extrusion {
        bottom: 0.0,
        top: 4.0,
        top_edge: Edge::Fillet(0.4),
        ..up(4.0)
    };
    let body = extrude(&sides, &frame).unwrap();
    assert!(closed(&body.indices, &body.positions));
    let at = |i: u32| glam::Vec3::from(body.positions[i as usize]).as_dvec3();
    let (mut area, mut covered) = (0.0, 0.0);
    for t in body.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(at);
        if [a, b, c].iter().all(|p| (p.y - 4.0).abs() < 1e-5) {
            let up = (b - a).cross(c - a).y / 2.0;
            area += up;
            covered += up.abs();
        }
    }
    // Every triangle of the top faces up, and they cover it once: the
    // outline moved 0.4 in, the hole 0.4 out.
    assert!((covered - area).abs() < 1e-6, "{covered} against {area}");
    let flat_top =
        signed_area(&rounded_square(16.6, 1.0)) - signed_area(&rounded_square(15.2, 0.9));
    assert!((area - flat_top).abs() < 0.05, "{area} against {flat_top}");
}
