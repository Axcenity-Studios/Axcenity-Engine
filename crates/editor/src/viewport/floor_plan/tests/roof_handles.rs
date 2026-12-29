//! A selected roof's handles in the Scene view: its peak, its corners
//! and sides, and turning its ridge.

use super::*;
use crate::viewport::floor_plan::roof_handles::{Handle, handles};

/// A plan with walls round a 30 by 20 house and a gable roof, drawn
/// round `outline` ("" for the walls'), selected.
fn house(outline: &str) -> (egui::Context, World, InstanceId, InstanceId) {
    let (ctx, mut world, plan) = setup();
    let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        add_wall(&mut world, plan, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(roof, "Outline", Value::String(outline.to_owned()))
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    (ctx, world, plan, roof)
}

/// Seen from the front, a little above, so up and down drag.
fn side_screen() -> Screen {
    let camera = Camera {
        position: Vec3::new(15.0, 30.0, -45.0),
        look_at: Vec3::new(15.0, 10.0, 10.0),
        fov_y_degrees: 60.0,
    };
    Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE))
}

/// Where `handle` of the plan's first roof is on `screen`.
fn handle_at(world: &World, plan: InstanceId, handle: Handle, screen: &Screen) -> egui::Pos2 {
    let read = Plan::of(world, plan).unwrap();
    let (_, at) = handles(&read, &read.roofs[0])
        .into_iter()
        .find(|(h, _)| *h == handle)
        .unwrap_or_else(|| panic!("no {handle:?}"));
    screen.point(at).unwrap()
}

/// The actions of a press at `from`, a drag to `to` and a let go, on
/// `screen` with `roof` selected.
fn drag_on(
    ctx: &egui::Context,
    (screen, roof): (&Screen, InstanceId),
    input: &mut PlanInput,
    world: &World,
    plan: InstanceId,
    (from, to): (egui::Pos2, egui::Pos2),
) -> Vec<PlanAction> {
    let selection = [roof];
    [
        vec![egui::Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
        vec![egui::Event::PointerMoved(to)],
        vec![button(to, false)],
        vec![],
    ]
    .into_iter()
    .filter_map(|events| frame_on(ctx, (screen, &selection), input, world, plan, events).0)
    .collect()
}

#[test]
fn dragging_a_selected_roofs_peak_up_sets_its_height() {
    let (ctx, world, plan, roof) = house("");
    let screen = side_screen();
    let mut input = PlanInput::default();
    let from = handle_at(&world, plan, Handle::Peak, &screen);
    let made = drag_on(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        (from, from - egui::vec2(0.0, 60.0)),
    );
    let Some(PlanAction::SetNumbers { label, values }) = made.last() else {
        panic!("{made:?}");
    };
    assert_eq!(*label, "Set Roof Height");
    let [(id, "Height", height)] = values.as_slice() else {
        panic!("{values:?}");
    };
    assert_eq!(*id, roof);
    // At 30° over a 20 wide house the peak is about 6 up; dragged higher.
    assert!(*height > 7.0, "{height}");
    assert!(input.released);
}

#[test]
fn dragging_a_drawn_roofs_corner_and_side_reshapes_its_outline() {
    let (ctx, world, plan, roof) = house("0 0, 30 0, 30 20, 0 20");
    let screen = screen();
    let mut input = PlanInput::default();
    let base = 10.0;
    let spot_up = |at: (f32, f32)| screen.point(Vec3::new(at.0, base, at.1)).unwrap();
    let from = handle_at(&world, plan, Handle::Corner(2), &screen);
    let made = drag_on(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        (from, spot_up((34.0, 24.0))),
    );
    let Some(PlanAction::SetRoofOutline { outline, what, .. }) = made.last() else {
        panic!("{made:?}");
    };
    assert_eq!(*what, "Move a corner of");
    assert_eq!(outline, "0 0, 30 0, 34 24, 0 20");
    // A side's bar drags the side out, both its corners with it.
    let from = handle_at(&world, plan, Handle::Side(0), &screen);
    let made = drag_on(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        (from, spot_up((15.0, -5.0))),
    );
    let Some(PlanAction::SetRoofOutline { outline, .. }) = made.last() else {
        panic!("{made:?}");
    };
    assert_eq!(outline, "0 -5, 30 -5, 30 20, 0 20");
}

/// A frame with `events`, `roof` selected, seen on `screen`.
fn frame_with(
    ctx: &egui::Context,
    (screen, roof): (&Screen, InstanceId),
    input: &mut PlanInput,
    world: &World,
    plan: InstanceId,
    events: Vec<egui::Event>,
) -> Option<PlanAction> {
    frame_on(ctx, (screen, &[roof]), input, world, plan, events).0
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_clicked_handle_takes_a_typed_value_and_a_picked_corner_is_deleted() {
    let (ctx, world, plan, roof) = house("0 0, 30 0, 30 20, 0 20");
    let screen = screen();
    let mut input = PlanInput::default();
    // Click a side: picked. Type 4 and Enter: the side moves 4 out.
    let at = handle_at(&world, plan, Handle::Side(1), &screen);
    let made = drag_on(&ctx, (&screen, roof), &mut input, &world, plan, (at, at));
    assert!(
        made.iter().all(|a| matches!(a, PlanAction::Pick(_))),
        "{made:?}"
    );
    assert!(input.takes_keys(), "a picked handle takes the keys");
    frame_with(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        vec![egui::Event::Text("4".to_owned())],
    );
    let done = frame_with(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        vec![key(egui::Key::Enter)],
    );
    let Some(PlanAction::SetRoofOutline { outline, what, .. }) = done else {
        panic!("{done:?}");
    };
    assert_eq!(what, "Move a side of");
    assert_eq!(outline, "0 0, 34 0, 34 20, 0 20");
    // Click a corner, then Delete: it's taken away.
    let at = handle_at(&world, plan, Handle::Corner(3), &screen);
    drag_on(&ctx, (&screen, roof), &mut input, &world, plan, (at, at));
    let done = frame_with(
        &ctx,
        (&screen, roof),
        &mut input,
        &world,
        plan,
        vec![key(egui::Key::Delete)],
    );
    let Some(PlanAction::SetRoofOutline { outline, what, .. }) = done else {
        panic!("{done:?}");
    };
    assert_eq!(what, "Take a corner away from");
    assert_eq!(outline, "0 0, 30 0, 30 20");
    // Esc lets go: the keys are the editor's again.
    let at = handle_at(&world, plan, Handle::Peak, &side_screen());
    drag_on(
        &ctx,
        (&side_screen(), roof),
        &mut input,
        &world,
        plan,
        (at, at),
    );
    assert!(input.takes_keys());
    frame_with(
        &ctx,
        (&side_screen(), roof),
        &mut input,
        &world,
        plan,
        vec![key(egui::Key::Escape)],
    );
    assert!(!input.takes_keys());
}

#[test]
fn double_clicking_a_drawn_roofs_side_adds_a_corner() {
    let (ctx, world, plan, roof) = house("0 0, 30 0, 30 20, 0 20");
    let screen = screen();
    let mut input = PlanInput::default();
    let at = handle_at(&world, plan, Handle::Side(1), &screen);
    let made: Vec<PlanAction> = [
        vec![egui::Event::PointerMoved(at)],
        vec![button(at, true)],
        vec![button(at, false)],
        vec![button(at, true)],
        vec![button(at, false)],
        vec![],
    ]
    .into_iter()
    .filter_map(|events| frame_with(&ctx, (&screen, roof), &mut input, &world, plan, events))
    .collect();
    let Some(PlanAction::SetRoofOutline { outline, what, .. }) = made.last() else {
        panic!("{made:?}");
    };
    assert_eq!(*what, "Add a corner to");
    assert_eq!(outline, "0 0, 30 0, 30 10, 30 20, 0 20");
}

#[test]
fn clicking_a_gable_roofs_ring_turns_its_ridge_and_an_end_switch_slopes_that_end() {
    let (ctx, mut world, plan, roof) = house("");
    let side = side_screen();
    let mut input = PlanInput::default();
    let at = handle_at(&world, plan, Handle::Ridge, &side);
    let made = drag_on(&ctx, (&side, roof), &mut input, &world, plan, (at, at));
    let Some(PlanAction::SetGableEnds {
        points,
        shape,
        what,
        ..
    }) = made.last()
    else {
        panic!("{made:?}");
    };
    assert_eq!(*what, "Turn the Ridge of");
    assert_eq!(*shape, None);
    // The long sides' middles.
    let mut got: Vec<&str> = points.split(", ").collect();
    got.sort();
    assert_eq!(got, ["15 0", "15 20"]);
    // Each edge has a switch; the short end at x 30 is a gable: a click
    // slopes it.
    let read = Plan::of(&world, plan).unwrap();
    let ends = axcenity_procedural::floor_plan::roof_ends(&read, &read.roofs[0]);
    let (line, flags) = &ends[0];
    let edge = (0..line.len())
        .find(|&i| flags[i] && line[i].x > 29.0 && line[(i + 1) % line.len()].x > 29.0)
        .expect("an end at x 30");
    let top = screen();
    let at = handle_at(&world, plan, Handle::End { outline: 0, edge }, &top);
    let made = drag_on(&ctx, (&top, roof), &mut input, &world, plan, (at, at));
    let Some(PlanAction::SetGableEnds { points, what, .. }) = made.last() else {
        panic!("{made:?}");
    };
    assert_eq!(*what, "Slope an Edge of");
    assert_eq!(points, "0 10");
    // On a hip roof, a click on an edge gives it a gable end: the roof
    // becomes a gable roof with that end only.
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Hip".to_owned(),
            }),
        )
        .unwrap();
    let at = handle_at(&world, plan, Handle::End { outline: 0, edge }, &top);
    let made = drag_on(&ctx, (&top, roof), &mut input, &world, plan, (at, at));
    let Some(PlanAction::SetGableEnds {
        points,
        shape,
        what,
        ..
    }) = made.last()
    else {
        panic!("{made:?}");
    };
    assert_eq!(*what, "Gable an Edge of");
    assert_eq!(*shape, Some(RoofShape::Gable));
    assert_eq!(points, "30 10");
}

#[test]
fn tab_sets_a_picked_handles_typed_value_and_picks_the_next() {
    let (ctx, world, plan, roof) = house("0 0, 30 0, 30 20, 0 20");
    let screen = side_screen();
    let mut input = PlanInput::default();
    let at = handle_at(&world, plan, Handle::Peak, &screen);
    drag_on(&ctx, (&screen, roof), &mut input, &world, plan, (at, at));
    let typed = |input: &mut PlanInput, text: &str| {
        frame_with(
            &ctx,
            (&screen, roof),
            input,
            &world,
            plan,
            vec![egui::Event::Text(text.to_owned())],
        );
    };
    let tab = |input: &mut PlanInput, modifiers: egui::Modifiers| {
        let event = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        frame_with(&ctx, (&screen, roof), input, &world, plan, vec![event])
    };
    let picked = |input: &PlanInput| input.roof_picked.map(|(_, h)| h);
    // The peak: 8 and Tab sets its height and picks how high it stands.
    typed(&mut input, "8");
    let done = tab(&mut input, egui::Modifiers::NONE);
    let Some(PlanAction::SetNumbers { label, values }) = done else {
        panic!("{done:?}");
    };
    assert_eq!(label, "Set Roof Height");
    assert_eq!(values, vec![(roof, "Height", 8.0)]);
    assert_eq!(picked(&input), Some(Handle::Raise));
    assert!(input.typed.is_empty());
    // Tab with nothing typed changes nothing and goes on to the eaves.
    assert!(tab(&mut input, egui::Modifiers::NONE).is_none());
    assert!(matches!(picked(&input), Some(Handle::Overhang { .. })));
    // Then the drawn roof's sides, in order, and round to the peak.
    for k in 0..4 {
        tab(&mut input, egui::Modifiers::NONE);
        assert_eq!(picked(&input), Some(Handle::Side(k)));
    }
    tab(&mut input, egui::Modifiers::NONE);
    assert_eq!(picked(&input), Some(Handle::Peak));
    // Shift+Tab sets what's typed and goes back: round to the last side.
    typed(&mut input, "12");
    let done = tab(&mut input, egui::Modifiers::SHIFT);
    let Some(PlanAction::SetNumbers { values, .. }) = done else {
        panic!("{done:?}");
    };
    assert_eq!(values, vec![(roof, "Height", 12.0)]);
    assert_eq!(picked(&input), Some(Handle::Side(3)));
}
