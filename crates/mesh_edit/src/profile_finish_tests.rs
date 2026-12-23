//! Sketch modeling stage 4: rounded and bevelled edges, shells, rounded
//! sketch corners and patterns.

use glam::{DQuat, DVec2, DVec3};

use crate::profile::{
    Edge, Extrusion, Open, PathPoint, Pattern, Shape, Shell, arrange, extrude, outline, signed_area,
};

fn rectangle(size: (f64, f64)) -> Vec<Vec<DVec2>> {
    arrange(vec![outline(&Shape::Rectangle {
        center: DVec2::ZERO,
        size: DVec2::new(size.0, size.1),
        corner_radius: 0.0,
        rotation: 0.0,
    })])
}

fn up(top: f64) -> Extrusion {
    Extrusion {
        top,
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
fn a_filleted_top_edge_rounds_the_box_and_shades_smoothly_into_the_top() {
    let sides = rectangle((4.0, 2.0));
    let body = extrude(
        &sides,
        &Extrusion {
            top_edge: Edge::Fillet(0.5),
            ..up(3.0)
        },
    )
    .unwrap();
    assert!(closed(&body.indices, &body.positions));
    // A box less a quarter circle's corner along each top edge (and a
    // little more where the flattened arc cuts inside the true one).
    let (r, perimeter) = (0.5, 12.0);
    let removed =
        perimeter * r * r * (1.0 - std::f64::consts::FRAC_PI_4) - 4.0 * r * r * r * 0.1375;
    let volume = body.volume();
    assert!(
        volume < 24.0 - removed + 1e-3 && volume > 24.0 - removed - 0.1,
        "{volume}"
    );
    // The top is the box's less the radius all round; the bottom is the
    // whole box.
    let at = |y: f32| {
        body.positions
            .iter()
            .filter(move |p| (p[1] - y).abs() < 1e-5)
    };
    let widest_top = at(3.0).map(|p| p[0].abs()).fold(0.0f32, f32::max);
    assert!((widest_top - 1.5).abs() < 1e-4, "{widest_top}");
    assert!(at(0.0).any(|p| (p[0].abs() - 2.0).abs() < 1e-5));
    // Round the fillet, normals lean smoothly from the wall into the
    // top; the sharp bottom edge keeps them apart.
    for (p, n) in body.positions.iter().zip(&body.normals) {
        if (p[1] - 3.0).abs() < 1e-5 {
            assert!(n[1] > 0.9, "{p:?} {n:?}");
        }
        if p[1].abs() < 1e-5 {
            assert!(n[1] < -0.99 || n[1].abs() < 1e-5, "{p:?} {n:?}");
        }
    }
}

#[test]
fn chamfered_edges_cut_the_box_off_flat_at_both_ends() {
    let sides = rectangle((4.0, 2.0));
    let chamfer = Edge::Chamfer(0.5);
    let body = extrude(
        &sides,
        &Extrusion {
            bottom_edge: chamfer,
            top_edge: chamfer,
            ..up(3.0)
        },
    )
    .unwrap();
    assert!(closed(&body.indices, &body.positions));
    // Each end loses a wedge c²/2 along the perimeter, less the corner
    // pieces counted twice.
    let c: f64 = 0.5;
    let removed = 2.0 * (12.0 * c * c / 2.0 - 4.0 * c * c * c / 3.0);
    assert!(
        (body.volume() - (24.0 - removed)).abs() < 1e-4,
        "{}",
        body.volume()
    );
    // Still one convex piece: the box with its corners cut.
    assert_eq!(body.pieces.len(), 1);
}

#[test]
fn edges_too_big_for_the_solid_are_refused() {
    let sides = rectangle((2.0, 2.0));
    let both = |edge| Extrusion {
        bottom_edge: edge,
        top_edge: edge,
        ..up(3.0)
    };
    let taller = extrude(&sides, &both(Edge::Fillet(2.0))).unwrap_err();
    assert!(taller.contains("taller"), "{taller}");
    let wider = extrude(&sides, &both(Edge::Chamfer(1.25))).unwrap_err();
    assert!(wider.contains("too big"), "{wider}");
    // A size of 0 (or not a number) is a sharp edge.
    let sharp = extrude(&sides, &both(Edge::Fillet(f64::NAN))).unwrap();
    assert!((sharp.volume() - 12.0).abs() < 1e-4);
}

#[test]
fn a_shell_open_at_the_top_is_a_closed_box_with_walls_and_a_floor() {
    let sides = rectangle((4.0, 4.0));
    let body = extrude(
        &sides,
        &Extrusion {
            shell: Some(Shell {
                thickness: 0.25,
                open: Open::Top,
            }),
            ..up(3.0)
        },
    )
    .unwrap();
    assert!(closed(&body.indices, &body.positions));
    let inside = 3.5 * 3.5 * 2.75;
    assert!(
        (body.volume() - (48.0 - inside)).abs() < 1e-4,
        "{}",
        body.volume()
    );
    // Its floor is one piece and each wall another: the hollow is open
    // for things to fall into.
    assert_eq!(body.pieces.len(), 5);
    let floor = &body.pieces[0];
    assert!(floor.iter().all(|p| p[1] <= 0.25 + 1e-5));
    for wall in &body.pieces[1..] {
        assert!(wall.iter().all(|p| p[1] >= 0.25 - 1e-5));
        assert!(
            wall.iter()
                .any(|p| p[0].abs() < 1.75 + 1e-4 && p[2].abs() < 1.75 + 1e-4)
        );
    }
}

#[test]
fn a_shell_open_at_both_ends_is_a_tube_and_one_open_below_is_a_cover() {
    let circle = arrange(vec![outline(&Shape::Circle {
        center: DVec2::ZERO,
        radius: 1.0,
    })]);
    let shell = |open| {
        Some(Shell {
            thickness: 0.1,
            open,
        })
    };
    let tube = extrude(
        &circle,
        &Extrusion {
            shell: shell(Open::Both),
            ..up(2.0)
        },
    )
    .unwrap();
    assert!(closed(&tube.indices, &tube.positions));
    let ring = std::f64::consts::PI * (1.0 - 0.81) * 2.0;
    assert!(
        (tube.volume() - ring).abs() < ring * 0.03,
        "{}",
        tube.volume()
    );
    // Nothing across the middle: no floor and no ceiling.
    assert!(
        tube.positions
            .iter()
            .all(|p| (p[0] * p[0] + p[2] * p[2]).sqrt() > 0.85)
    );

    // A cover: closed on top, rounded there, open underneath.
    let cover = extrude(
        &circle,
        &Extrusion {
            shell: shell(Open::Bottom),
            top_edge: Edge::Fillet(0.15),
            bottom_edge: Edge::Fillet(0.15),
            ..up(2.0)
        },
    )
    .unwrap();
    assert!(closed(&cover.indices, &cover.positions));
    // The open bottom stays sharp; the top is rounded in.
    let widest_at = |y: f32| {
        cover
            .positions
            .iter()
            .filter(|p| (p[1] - y).abs() < 1e-5)
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0f32, f32::max)
    };
    assert!(widest_at(0.0) > 0.99);
    assert!(widest_at(2.0) < 0.86);
    // A fillet more than twice the wall would break through it.
    let through = extrude(
        &circle,
        &Extrusion {
            shell: shell(Open::Bottom),
            top_edge: Edge::Fillet(0.5),
            ..up(2.0)
        },
    )
    .unwrap_err();
    assert!(through.contains("twice"), "{through}");
}

#[test]
fn a_shell_too_thick_for_its_shape_or_height_is_refused() {
    let sides = rectangle((4.0, 4.0));
    let shell = |thickness, open| Extrusion {
        shell: Some(Shell { thickness, open }),
        ..up(3.0)
    };
    let too_wide = extrude(&sides, &shell(2.5, Open::Top)).unwrap_err();
    assert!(too_wide.contains("too much"), "{too_wide}");
    let no_room = extrude(&sides, &shell(3.0, Open::Top)).unwrap_err();
    assert!(no_room.contains("no room"), "{no_room}");
    // Open at both ends, only the width matters.
    assert!(extrude(&sides, &shell(1.5, Open::Both)).is_ok());
}

#[test]
fn rounded_sketch_corners_take_their_arcs_area_and_never_overlap() {
    let square = |radius: f64| {
        Shape::Path(
            [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)]
                .map(|(x, y)| PathPoint::rounded(DVec2::new(x, y), radius))
                .to_vec(),
        )
    };
    let area = signed_area(&outline(&square(1.0)));
    // Each arc's chords stay within the tolerance of it, inside it.
    let expected = 16.0 - 4.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!(
        area < expected && area > expected - 0.05,
        "{area} vs {expected}"
    );
    // Too big an arc is as big as the sides allow: a circle.
    let area = signed_area(&outline(&square(10.0)));
    let circle = std::f64::consts::PI * 4.0;
    assert!(area < circle && area > circle - 0.1, "{area}");
    // A rounded inside corner of an L fills in.
    let corner = |x, y| PathPoint::corner(DVec2::new(x, y));
    let l_shape = Shape::Path(vec![
        corner(0.0, 0.0),
        corner(4.0, 0.0),
        corner(4.0, 1.0),
        PathPoint::rounded(DVec2::new(1.0, 1.0), 0.5),
        corner(1.0, 4.0),
        corner(0.0, 4.0),
    ]);
    let area = signed_area(&outline(&l_shape));
    let filled = 7.0 + 0.25 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!((area - filled).abs() < 0.01, "{area} vs {filled}");
}

#[test]
fn patterns_set_copies_out_in_a_row_a_grid_and_round_a_circle() {
    let row = Pattern::Row {
        count: 3,
        step: DVec2::new(5.0, 1.0),
    }
    .places();
    assert_eq!(row.len(), 3);
    assert_eq!(row[2].apply(DVec2::ZERO), DVec2::new(10.0, 2.0));
    let grid = Pattern::Grid {
        columns: 2,
        rows: 3,
        spacing: DVec2::new(2.0, 4.0),
    }
    .places();
    assert_eq!(grid.len(), 6);
    assert_eq!(grid[5].apply(DVec2::ZERO), DVec2::new(2.0, 8.0));
    // A whole turn shares the circle out; half a turn ends on the far
    // side.
    let whole = Pattern::Circle {
        count: 4,
        center: DVec2::ZERO,
        angle: 360.0,
    }
    .places();
    assert!(
        whole[1]
            .apply(DVec2::new(3.0, 0.0))
            .distance(DVec2::new(0.0, 3.0))
            < 1e-9
    );
    let half = Pattern::Circle {
        count: 3,
        center: DVec2::new(1.0, 0.0),
        angle: 180.0,
    }
    .places();
    assert!(
        half[2]
            .apply(DVec2::new(3.0, 0.0))
            .distance(DVec2::new(-1.0, 0.0))
            < 1e-9
    );
    // Never more than the most copies, never none.
    let many = Pattern::Row {
        count: 100_000,
        step: DVec2::X,
    };
    assert_eq!(many.places().len(), crate::profile::MOST_COPIES as usize);
    assert_eq!(
        Pattern::Row {
            count: 0,
            step: DVec2::X
        }
        .places()
        .len(),
        1
    );
}

#[test]
fn a_patterned_solid_is_its_copies_in_one_body_on_its_own_plane_or_in_the_world() {
    let body = extrude(&rectangle((1.0, 1.0)), &up(1.0)).unwrap();
    let moved = arrange(vec![outline(&Shape::Rectangle {
        center: DVec2::new(3.0, 0.0),
        size: DVec2::ONE,
        corner_radius: 0.0,
        rotation: 0.0,
    })]);
    let body_at_3 = extrude(&moved, &up(1.0)).unwrap();
    let ring = Pattern::Circle {
        count: 4,
        center: DVec2::ZERO,
        angle: 360.0,
    }
    .places();
    let copies = body_at_3.patterned(&ring);
    assert!((copies.volume() - 4.0).abs() < 1e-4);
    assert_eq!(copies.pieces.len(), 4);
    // The second copy is a quarter turn on: at the plane's Y, the
    // solid's Z.
    let second = &copies.positions[body.positions.len()..2 * body.positions.len()];
    let middle = second
        .iter()
        .fold(DVec3::ZERO, |sum, p| sum + DVec3::from(p.map(f64::from)))
        / second.len() as f64;
    assert!(
        (middle.z - 3.0).abs() < 1e-4 && middle.x.abs() < 1e-4,
        "{middle}"
    );
    // Normals turn with their copies.
    let n = copies.normals.len() / 4;
    for (a, b) in copies.normals[..n].iter().zip(&copies.normals[n..2 * n]) {
        assert!(
            (a[0] - b[2]).abs() < 1e-5 && (a[2] + b[0]).abs() < 1e-5,
            "{a:?} {b:?}"
        );
    }

    // In the world, the copies are set out on the plane wherever it is.
    let origin = DVec3::new(1.0, 2.0, 3.0);
    let turn = DQuat::from_rotation_x(0.7) * DQuat::from_rotation_y(0.3);
    let place = |p: [f32; 3]| {
        (origin + turn * DVec3::from(p.map(f64::from)))
            .as_vec3()
            .to_array()
    };
    let mut in_world = body_at_3.clone();
    in_world.positions = in_world.positions.iter().map(|&p| place(p)).collect();
    let world_copies = in_world.patterned_in(&ring, origin, turn);
    for (a, b) in world_copies.positions.iter().zip(&copies.positions) {
        let b = place(*b);
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-4), "{a:?} {b:?}");
    }
}
