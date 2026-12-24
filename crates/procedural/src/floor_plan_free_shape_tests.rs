//! Free-shaped openings (`floor_plan/openings/free_shape.rs`): points and
//! bent edges in an opening's box, cut in its wall and glazed as one
//! fixed light.

use axcenity_core::Value;
use glam::Vec2;

use crate::building::Look;
use crate::floor_plan::{FreeShape, OpeningTop, ShapePoint, opening_blocks, wall_blocks};
use crate::floor_plan_shaped_tests::{area, house, meshes, read, solid, top};

/// The box of a window 4 wide and 6 tall, 3 up.
const RECT: (f32, f32, f32, f32) = (0.0, 4.0, 3.0, 9.0);

fn shape(text: &str) -> FreeShape {
    FreeShape::of(text).unwrap()
}

#[test]
fn a_free_shape_is_written_down_and_read_back_the_same() {
    let made = shape("0 0 0, 1 0 0, 1 0.7 0.5, 0 0.7");
    assert_eq!(made.points().len(), 4);
    assert_eq!(made.points()[2], ShapePoint::new(1.0, 0.7, 0.5));
    assert_eq!(made.text(), "0 0 0, 1 0 0, 1 0.7 0.5, 0 0.7 0");
    assert_eq!(FreeShape::of(&made.text()), Some(made));
    // Kept in the box, bends kept sane; too few points or a word isn't one.
    let kept = shape("-1 0 0, 2 0 3, 0.5 1 0");
    assert_eq!(kept.points()[0].at, Vec2::new(0.0, 0.0));
    assert_eq!(kept.points()[1], ShapePoint::new(1.0, 0.0, 1.0));
    assert_eq!(FreeShape::of("0 0, 1 0"), None);
    assert_eq!(FreeShape::of("0 0, 1 0, up 1"), None);
    assert_eq!(FreeShape::of(""), None);
}

#[test]
fn straight_edges_make_the_points_and_a_bend_bows_the_edge_out_by_its_amount() {
    let square = FreeShape::rectangle().outline(RECT).unwrap();
    assert_eq!(square.len(), 4);
    assert!((area(&square) - 24.0).abs() < 1e-4);
    // The top edge bowed out by a quarter of its length: its middle 1
    // over the straight line, the curve between.
    let bowed = shape("0 0 0, 1 0 0, 1 0.5 0.25, 0 0.5 0");
    let middle = bowed.edge_middle(RECT, 2);
    assert!((middle - Vec2::new(2.0, 7.0)).length() < 1e-4, "{middle}");
    let outline = bowed.outline(RECT).unwrap();
    let highest = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!((highest - 7.0).abs() < 0.02, "{highest}");
    assert!(area(&outline) > 12.0 + 2.0);
    // Bowed in, it takes area away instead.
    let dented = shape("0 0 0, 1 0 0, 1 0.5 -0.25, 0 0.5 0");
    assert!(area(&dented.outline(RECT).unwrap()) < 12.0 - 2.0);
    // A point's order doesn't change which way is out.
    let clockwise = shape("0 0.5 0.25, 1 0.5 0, 1 0 0, 0 0 0");
    let highest = clockwise
        .outline(RECT)
        .unwrap()
        .iter()
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!((highest - 7.0).abs() < 0.02, "{highest}");
}

#[test]
fn a_shape_that_crosses_itself_is_refused_and_its_hole_is_its_box() {
    // A bow tie.
    let tie = shape("0 0 0, 1 1 0, 1 0 0, 0 1 0");
    assert_eq!(tie.outline(RECT), None);
    let square = FreeShape::rectangle();
    // Dragging a corner across makes one, so the drag is refused.
    assert_eq!(square.moved(RECT, 0, Vec2::new(1.0, 0.8)), None);
    assert!(square.moved(RECT, 0, Vec2::new(0.3, 0.2)).is_some());
    let (world, plan, id) = house(
        "Window",
        &[
            ("Height", Value::Number(6.0)),
            ("Top", top("Free")),
            ("ShapePoints", Value::String(tie.text())),
        ],
    );
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert!((area(&hole.outline()) - 24.0).abs() < 1e-3);
}

#[test]
fn points_are_added_on_an_edges_curve_and_removed_down_to_three() {
    let bowed = shape("0 0 0, 1 0 0, 1 0.5 0.25, 0 0.5 0");
    let before = area(&bowed.outline(RECT).unwrap());
    let split = bowed.split(RECT, 2).unwrap();
    assert_eq!(split.points().len(), 5);
    // The new point is on the curve's middle, and the curve hardly moves.
    assert!((split.place(RECT, 3) - Vec2::new(2.0, 7.0)).length() < 1e-4);
    let after = area(&split.outline(RECT).unwrap());
    assert!(
        (after - before).abs() < before * 0.01,
        "{before} vs {after}"
    );
    // Removing it again straightens the edge it leaves.
    let back = split.removed(RECT, 3).unwrap();
    assert_eq!(back.points().len(), 4);
    assert_eq!(back.points()[2].bend, 0.0);
    let triangle = shape("0 0 0, 1 0 0, 0.5 1 0");
    assert_eq!(triangle.removed(RECT, 0), None);
    // Bending to a spot sets how far it bows.
    let bent = FreeShape::rectangle()
        .bent(RECT, 2, Vec2::new(2.0, 10.5))
        .unwrap();
    assert!((bent.points()[2].bend - 0.375).abs() < 1e-4);
    assert!(FreeShape::rectangle().straightened() == FreeShape::rectangle());
}

#[test]
fn another_top_starts_a_free_shape_that_looks_like_it() {
    for (name, rise) in [
        ("Round", 2.0),
        ("Segmental", 0.6),
        ("Pointed", 3.0),
        ("Circle", 0.0),
    ] {
        let (world, plan, id) = house(
            "Window",
            &[
                ("Height", Value::Number(6.0)),
                ("Top", top(name)),
                ("TopRise", Value::Number(rise)),
            ],
        );
        let (p, _) = read(&world, plan);
        let hole = p
            .hole(p.openings.iter().find(|o| o.id == id).unwrap())
            .unwrap();
        let free = FreeShape::from_hole(&hole);
        let rect = (hole.from, hole.to, hole.sill, hole.top);
        let (theirs, ours) = (area(&hole.outline()), area(&free.outline(rect).unwrap()));
        // Within a few percent: a Bezier is nearly an arc.
        assert!(
            (theirs - ours).abs() < theirs * 0.04,
            "{name}: {theirs} vs {ours}"
        );
    }
}

#[test]
fn a_free_window_takes_only_its_shape_out_of_the_wall_and_is_one_fixed_light() {
    // A house shape: square sides and a peak bowed out a little.
    let points = "0 0 0, 1 0 0, 1 0.6 0.05, 0.5 1 0.05, 0 0.6 0";
    let size = [("Height", Value::Number(6.0))];
    let (world, plan, _) = house("Window", &size);
    let (flat_plan, flat_layout) = read(&world, plan);
    let flat = solid(&wall_blocks(&flat_plan, &flat_layout, 0));
    let (world, plan, id) = house(
        "Window",
        &[
            ("Height", Value::Number(6.0)),
            ("Top", top("Free")),
            ("ShapePoints", Value::String(points.to_owned())),
            ("PanesAcross", Value::Number(2.0)),
        ],
    );
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let hole = p.hole(opening).unwrap();
    assert_eq!(hole.shape, OpeningTop::Free);
    let filled = 24.0 - area(&hole.outline());
    let made = solid(&wall_blocks(&p, &layout, 0)) - flat;
    assert!((made - filled).abs() < 0.01, "{made} vs {filled}");
    let blocks = opening_blocks(&p, &layout, opening);
    assert!(blocks.iter().all(|b| b.name != "Sash"));
    assert_eq!(meshes(&blocks, "Frame").len(), 1);
    assert_eq!(meshes(&blocks, "Glass").len(), 1);
    for block in &blocks {
        if let Look::Swept(swept) = &block.look {
            assert!(swept.body.volume() > 0.0, "{}", block.name);
        }
    }
}

#[test]
fn a_door_or_a_free_top_without_points_keeps_its_box() {
    let points = Value::String("0 0 0, 1 0 0, 0.5 1 0".to_owned());
    let (world, plan, id) = house("Door", &[("Top", top("Free")), ("ShapePoints", points)]);
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert_eq!(hole.shape, OpeningTop::Flat);
    let (world, plan, id) = house("Window", &[("Top", top("Free"))]);
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert_eq!(hole.shape, OpeningTop::Flat);
    assert!(!hole.is_shaped());
}

#[test]
fn a_star_too_narrow_for_its_frame_still_gets_its_glass() {
    let star =
        "0.5 0 0, 0.62 0.38 0, 1 0.5 0, 0.62 0.62 0, 0.5 1 0, 0.38 0.62 0, 0 0.5 0, 0.38 0.38 0";
    let (world, plan, id) = house(
        "Window",
        &[
            ("Width", Value::Number(4.2)),
            ("Height", Value::Number(4.2)),
            ("Top", top("Free")),
            ("ShapePoints", Value::String(star.to_owned())),
        ],
    );
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let blocks = opening_blocks(&p, &layout, opening);
    let glass = meshes(&blocks, "Glass");
    assert_eq!(glass.len(), 1);
    // The frame never fills the light: there's glass across most of it.
    let Look::Swept(swept) = &glass[0].look else {
        unreachable!()
    };
    let hole = p.hole(opening).unwrap();
    // Its glass is 0.1 thick.
    let glazed = swept.body.volume() as f32 / 0.1;
    assert!(glazed > area(&hole.outline()) * 0.4, "{glazed}");
}
