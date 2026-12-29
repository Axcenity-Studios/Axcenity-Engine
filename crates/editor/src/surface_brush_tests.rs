//! The Paint Surfaces brush: dabs on a wall, layers made where they're
//! missing, erasing, Fill and Clear, and the spacing of a stroke.

use super::*;
use axcenity_core::Vector3;
use axcenity_core::surface_paint::PaintMask;

/// A wall 8 wide, 4 high and 0.5 thick at (0, 2, 0), facing +Z.
fn wall(world: &mut World) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    world
        .set_property(part, "Size", Value::Vector3(Vector3::new(8.0, 4.0, 0.5)))
        .unwrap();
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(0.0, 2.0, 0.0)),
        )
        .unwrap();
    part
}

fn moss_brush() -> SurfaceBrush {
    SurfaceBrush {
        strength: 1.0,
        layer: BrushLayer::Look(Look::built_in(Material::Slate)),
        ..SurfaceBrush::default()
    }
}

/// The share of `layer` on the wall's front at (x, y) in its frame.
fn share(world: &World, part: InstanceId, x: f32, y: f32, layer: usize) -> f32 {
    let paint = paint_of(world, part).unwrap();
    let mask = axcenity_procedural::paint_frame::mask_of(world, paint);
    mask.shares_at([x, y, 0.25], [0.0, 0.0, 1.0])[layer]
}

#[test]
fn a_dab_makes_the_paint_and_its_layer_and_builds_up() {
    let mut world = World::new();
    let part = wall(&mut world);
    let brush = moss_brush();
    let front = Vec3::new(0.0, 2.0, 0.25);
    assert!(dab(
        &mut world,
        part,
        (front, Vec3::Z),
        (1.0, 1.0),
        &brush,
        false
    ));
    let paint = paint_of(&world, part).expect("a SurfacePaint made at the first dab");
    assert_eq!(layers_in(&world, paint).len(), 1);
    let once = share(&world, part, 0.0, 0.0, 1);
    assert!(once > 0.2 && once < 0.6, "one dab covers part way: {once}");
    for _ in 0..12 {
        dab(
            &mut world,
            part,
            (front, Vec3::Z),
            (1.0, 1.0),
            &brush,
            false,
        );
    }
    assert!(share(&world, part, 0.0, 0.0, 1) > 0.95);
    // Painting the same look again uses the same layer.
    assert_eq!(layers_in(&world, paint).len(), 1);
    // The back of the wall isn't painted.
    let mask = axcenity_procedural::paint_frame::mask_of(&world, paint);
    assert_eq!(mask.shares_at([0.0, 0.0, -0.25], [0.0, 0.0, -1.0])[1], 0.0);
}

#[test]
fn shift_paints_the_own_look_back_and_a_bare_part_stays_bare() {
    let mut world = World::new();
    let part = wall(&mut world);
    let brush = moss_brush();
    let front = Vec3::new(0.0, 2.0, 0.25);
    // Erasing a part with no paint makes nothing.
    assert!(!dab(
        &mut world,
        part,
        (front, Vec3::Z),
        (1.0, 1.0),
        &brush,
        true
    ));
    assert!(paint_of(&world, part).is_none());
    for _ in 0..12 {
        dab(
            &mut world,
            part,
            (front, Vec3::Z),
            (1.0, 1.0),
            &brush,
            false,
        );
    }
    for _ in 0..12 {
        dab(&mut world, part, (front, Vec3::Z), (1.0, 1.0), &brush, true);
    }
    assert!(share(&world, part, 0.0, 0.0, 0) > 0.95);
}

#[test]
fn fill_and_clear_cover_and_bare_every_selected_part() {
    let mut world = World::new();
    let first = wall(&mut world);
    let second = wall(&mut world);
    let brush = moss_brush();
    assert!(fill(&mut world, &[first, second], &brush.layer));
    for part in [first, second] {
        assert_eq!(share(&world, part, 3.5, 1.5, 1), 1.0);
        let mask =
            axcenity_procedural::paint_frame::mask_of(&world, paint_of(&world, part).unwrap());
        assert_eq!(mask.shares_at([0.0, 0.0, -0.25], [0.0, 0.0, -1.0])[1], 1.0);
    }
    // The layer row shows the one look the two walls share.
    assert_eq!(looks(&world, &[first, second]).len(), 1);
    assert!(clear(&mut world, &[first], &brush.layer));
    assert_eq!(share(&world, first, 3.5, 1.5, 1), 0.0);
    assert_eq!(share(&world, second, 3.5, 1.5, 1), 1.0);
    // Fill with the own look takes all the paint off.
    assert!(fill(&mut world, &[second], &BrushLayer::OwnLook));
    let data = world
        .get(paint_of(&world, second).unwrap())
        .unwrap()
        .property("Data")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    assert!(PaintMask::decode(&data, 16.0).unwrap().is_empty());
}

#[test]
fn a_selected_layer_or_paint_stands_for_its_part() {
    let mut world = World::new();
    let part = wall(&mut world);
    let (paint, _) = layer_for(&mut world, part, &Look::built_in(Material::Brick)).unwrap();
    let layer = layers_in(&world, paint)[0];
    assert_eq!(parts(&world, &[layer]), [part]);
    assert_eq!(parts(&world, &[paint, part]), [part]);
    assert!(parts(&world, &[world.workspace()]).is_empty());
}

fn stroke() -> Stroke {
    Stroke {
        before: World::new(),
        path: None,
        radius: 20.0,
        held: 0.0,
        erase: false,
        changed: false,
    }
}

#[test]
fn a_stroke_dabs_every_quarter_radius_and_again_while_held() {
    let mut stroke = stroke();
    let style = StrokeStyle::default();
    let at = |x: f32| egui::pos2(x, 100.0);
    // A brush 20 points across: a dab at the press, then one each 5.
    assert_eq!(
        stroke_dabs(&mut stroke, style, at(100.0), 20.0, 0.016, false).len(),
        1
    );
    assert_eq!(
        stroke_dabs(&mut stroke, style, at(120.0), 20.0, 0.016, false).len(),
        4
    );
    // Held still, a dab every HOLD_EVERY seconds (0.08): two in 0.2.
    let held: usize = (0..10)
        .map(|_| stroke_dabs(&mut stroke, style, at(120.0), 20.0, 0.02, false).len())
        .sum();
    assert_eq!(held, 2);
    assert!(stroke_dabs(&mut stroke, style, at(120.0), 20.0, 0.016, true).is_empty());
}

#[test]
fn a_line_stroke_lays_its_dabs_when_the_button_comes_up_and_spray_scatters_them() {
    let at = |x: f32| egui::pos2(x, 100.0);
    let line = StrokeStyle {
        kind: StrokeKind::Line,
        ..StrokeStyle::default()
    };
    let mut stroke = stroke();
    assert!(stroke_dabs(&mut stroke, line, at(100.0), 20.0, 0.016, false).is_empty());
    // Held still, a line lays nothing more until it's let go.
    for _ in 0..10 {
        assert!(stroke_dabs(&mut stroke, line, at(200.0), 20.0, 0.02, false).is_empty());
    }
    let dabs = stroke_dabs(&mut stroke, line, at(200.0), 20.0, 0.016, true);
    assert!(dabs.len() >= 20, "{}", dabs.len());
    assert!(dabs.iter().all(|dab| (dab.at.y - 100.0).abs() < 1e-3));
    let spray = StrokeStyle {
        kind: StrokeKind::Spray,
        ..StrokeStyle::default()
    };
    let mut stroke = self::stroke();
    stroke_dabs(&mut stroke, spray, at(100.0), 20.0, 0.016, false);
    let dabs = stroke_dabs(&mut stroke, spray, at(200.0), 20.0, 0.016, false);
    assert!(dabs.iter().any(|dab| (dab.at.y - 100.0).abs() > 1.0));
    assert!(dabs.iter().all(|dab| dab.size <= 1.0));
}

#[test]
fn a_floor_plan_wall_is_painted_as_one_and_keeps_its_paint() {
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::PlanWall).unwrap();
    for (name, x) in [("Start", 0.0), ("End", 12.0)] {
        world
            .set_property(
                wall,
                name,
                Value::Vector2(axcenity_core::Vector2::new(x, 0.0)),
            )
            .unwrap();
    }
    world.set_parent(wall, Some(plan)).unwrap();
    let assets = axcenity_assets::Assets::default();
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(&mut world, &assets);
    // Selecting the wall paints the wall, not one of its pieces.
    assert!(paintable(&world, wall));
    assert_eq!(parts(&world, &[wall]), vec![wall]);
    let brush = moss_brush();
    let front = Vec3::new(6.0, 4.0, 0.5);
    assert!(dab(
        &mut world,
        wall,
        (front, Vec3::Z),
        (1.0, 1.0),
        &brush,
        false
    ));
    let paint = paint_of(&world, wall).expect("the wall's own SurfacePaint");
    assert!(!spline::is_generated(&world, paint), "saved with the wall");
    // The plan making its pieces again leaves the paint.
    world
        .set_property(
            wall,
            "End",
            Value::Vector2(axcenity_core::Vector2::new(14.0, 0.0)),
        )
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(paint_of(&world, wall), Some(paint));
    assert!(!paint_frame::mask_of(&world, paint).is_empty());
}

#[test]
fn alt_click_picks_the_look_on_top_or_the_parts_own_material() {
    let mut world = World::new();
    let part = wall(&mut world);
    world
        .set_property(part, "Material", Value::Material(Material::Brick))
        .unwrap();
    let red = axcenity_core::Color3::new(0.6, 0.2, 0.1);
    world
        .set_property(part, "Color", Value::Color3(red))
        .unwrap();
    let front = Vec3::new(0.0, 2.0, 0.25);
    // A bare part gives its own material and colour, to paint elsewhere.
    let BrushLayer::Look(own) = look_at(&world, part, front, Vec3::Z) else {
        panic!("a bare part's look");
    };
    assert_eq!(own.get("Material"), Some(&Value::Material(Material::Brick)));
    assert_eq!(own.get("Color"), Some(&Value::Color3(red)));
    // Painted over, the painted layer is on top there, but not beside it.
    let brush = moss_brush();
    for _ in 0..12 {
        dab(
            &mut world,
            part,
            (front, Vec3::Z),
            (1.0, 1.0),
            &brush,
            false,
        );
    }
    let BrushLayer::Look(look) = look_at(&world, part, front, Vec3::Z) else {
        panic!("the painted look");
    };
    assert_eq!(
        look.get("Material"),
        Some(&Value::Material(Material::Slate))
    );
    let BrushLayer::Look(beside) = look_at(&world, part, Vec3::new(3.5, 3.5, 0.25), Vec3::Z) else {
        panic!("the wall's own look beside the paint");
    };
    assert_eq!(
        beside.get("Material"),
        Some(&Value::Material(Material::Brick))
    );
}
