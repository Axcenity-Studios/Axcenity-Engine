//! The Draw Roof tool: a drag is a rectangle, clicks are an outline of
//! any shape, Enter finishes and Escape forgets.

use super::*;

/// The frames of a press at `from`, a drag to `to` and a let go there.
fn drag(
    ctx: &egui::Context,
    input: &mut PlanInput,
    world: &World,
    plan: InstanceId,
    (from, to): ((f32, f32), (f32, f32)),
) -> Vec<PlanAction> {
    let (from, to) = (spot(from), spot(to));
    [
        vec![egui::Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
        vec![egui::Event::PointerMoved(to)],
        vec![button(to, false)],
    ]
    .into_iter()
    .filter_map(|events| frame(ctx, input, world, plan, events).0)
    .collect()
}

fn roof_tool(shape: RoofShape) -> PlanInput {
    PlanInput {
        tool: PlanTool::Roof,
        roof_shape: shape,
        ..PlanInput::default()
    }
}

#[test]
fn dragging_with_the_roof_tool_draws_a_roof_of_the_picked_type_over_the_rectangle() {
    let (ctx, world, plan) = setup();
    let mut input = roof_tool(RoofShape::Hip);
    let made = drag(&ctx, &mut input, &world, plan, ((-4.0, -3.0), (8.0, 6.0)));
    let [PlanAction::AddRoof { shape, outline, .. }] = made.as_slice() else {
        panic!("{made:?}");
    };
    assert_eq!(*shape, RoofShape::Hip);
    assert_eq!(outline.len(), 4);
    for corner in [Vec2::new(-4.0, -3.0), Vec2::new(8.0, 6.0)] {
        assert!(outline.contains(&corner), "{corner} in {outline:?}");
    }
    assert!(!input.drawing());
}

#[test]
fn clicking_corners_with_the_roof_tool_draws_an_l_shaped_roof_closed_on_its_first_corner() {
    let (ctx, world, plan) = setup();
    let mut input = roof_tool(RoofShape::Gable);
    let corners = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 6.0),
        (6.0, 6.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    for at in corners {
        assert!(click(&ctx, &mut input, &world, plan, at).is_empty());
    }
    assert_eq!(input.roof_points.len(), 6);
    let made = click(&ctx, &mut input, &world, plan, (0.1, 0.1));
    let [PlanAction::AddRoof { shape, outline, .. }] = made.as_slice() else {
        panic!("{made:?}");
    };
    assert_eq!(*shape, RoofShape::Gable);
    assert_eq!(outline.len(), 6);
    let inner = Vec2::new(6.0, 6.0);
    assert!(
        outline.iter().any(|p| p.distance(inner) < 1e-3),
        "{outline:?}"
    );
    assert!(input.roof_points.is_empty());
}

#[test]
fn enter_finishes_the_roof_tools_outline_and_escape_forgets_it() {
    let (ctx, world, plan) = setup();
    let mut input = roof_tool(RoofShape::Shed);
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for at in [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0)] {
        click(&ctx, &mut input, &world, plan, at);
    }
    let (done, _) = frame(&ctx, &mut input, &world, plan, vec![key(egui::Key::Enter)]);
    let Some(PlanAction::AddRoof { outline, .. }) = done else {
        panic!("{done:?}");
    };
    assert_eq!(outline.len(), 3);
    // Two corners and Escape: nothing, and the tool starts again.
    for at in [(0.0, 0.0), (10.0, 0.0)] {
        click(&ctx, &mut input, &world, plan, at);
    }
    let (done, _) = frame(&ctx, &mut input, &world, plan, vec![key(egui::Key::Escape)]);
    assert!(done.is_none());
    assert!(!input.drawing());
}

#[test]
fn the_roof_tool_snaps_to_a_drawn_roofs_corners() {
    let (ctx, mut world, plan) = setup();
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Outline",
            Value::String("0.3 0.3, 10.3 0.3, 10.3 8.3, 0.3 8.3".to_owned()),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    let mut input = roof_tool(RoofShape::Gable);
    let near = spot((10.25, 8.2));
    for _ in 0..2 {
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::PointerMoved(near)],
        );
    }
    let hover = input.hover.expect("over the view");
    assert!(hover.at.distance(Vec2::new(10.3, 8.3)) < 1e-3, "{hover:?}");
}
