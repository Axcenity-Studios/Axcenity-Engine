use super::*;
use crate::viewport::floor_plan::PlanAction;

fn square(at: Vec2, size: f32) -> Vec<Vec2> {
    vec![
        at,
        at + Vec2::new(size, 0.0),
        at + Vec2::new(size, size),
        at + Vec2::new(0.0, size),
    ]
}

#[test]
fn outlines_overlap_only_when_they_really_cross() {
    let a = square(Vec2::ZERO, 2.0);
    assert!(overlaps(&a, &square(Vec2::new(1.0, 1.0), 2.0)));
    // Either way round.
    let mut b = square(Vec2::new(1.0, 1.0), 2.0);
    b.reverse();
    assert!(overlaps(&a, &b));
    // Side by side, touching: not a hit.
    assert!(!overlaps(&a, &square(Vec2::new(2.0, 0.0), 2.0)));
    assert!(!overlaps(&a, &square(Vec2::new(5.0, 5.0), 1.0)));
    // A square standing on its corner beside another, close but apart.
    let diamond = vec![
        Vec2::new(3.5, 1.0),
        Vec2::new(4.5, 2.0),
        Vec2::new(3.5, 3.0),
        Vec2::new(2.1, 2.0),
    ];
    assert!(!overlaps(&a, &diamond));
}

#[test]
fn even_stairs_pass_and_a_riser_or_tread_out_by_more_than_three_eighths_is_named() {
    lengths::set(axcenity_core::units::LengthUnit::Units);
    let (lines, ok) = evenness(&[0.55, 0.55, 0.55], &[0.8, 0.8]);
    assert!(ok && lines.is_empty());
    // ⅜ in is 0.0272 units: 0.02 apart is fine, 0.05 isn't.
    let (_, ok) = evenness(&[0.55, 0.57], &[0.8]);
    assert!(ok);
    let (lines, ok) = evenness(&[0.55, 0.6, 0.55], &[0.8, 0.85]);
    assert!(!ok);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("Risers differ by 0.05"), "{lines:?}");
    assert!(lines[1].starts_with("Treads differ by 0.05"), "{lines:?}");
}

#[test]
fn a_nosing_found_between_samples_is_moved_back_to_its_edge() {
    // A step up to 0.5 whose edge is at 1.013; sampled every 0.05 it was
    // first seen at 1.05.
    let surface = |along: f32| Some(if along >= 1.013 { 0.5 } else { 0.0 });
    let found = refined_nosings(surface, &[(1.05, 0.5)], 0.05);
    assert!((found[0] - 1.013).abs() < 0.001, "{found:?}");
    // One at the end of the line, where nothing climbs to it, stays put.
    let found = refined_nosings(surface, &[(4.0, 2.0)], 0.05);
    assert_eq!(found, vec![4.0]);
}

#[test]
fn a_beam_is_a_dip_but_a_sloping_ceiling_is_not() {
    let column = |heights: &[f32]| -> Vec<Option<Option<f32>>> {
        heights.iter().map(|&h| Some(Some(h))).collect()
    };
    // Sloping one way: no dip.
    let slope = Ceiling {
        grid: vec![column(&[3.0, 4.0, 5.0, 6.0]), column(&[3.0, 4.0, 5.0, 6.0])],
    };
    assert_eq!(slope.lowest_dip(), None);
    // A flat ceiling at 9 with a beam at 5 across its middle row.
    let beam = Ceiling {
        grid: vec![
            column(&[9.0, 9.0, 9.0]),
            column(&[5.0, 5.0, 5.0]),
            column(&[9.0, 9.0, 9.0]),
        ],
    };
    assert_eq!(beam.lowest_dip(), Some(5.0));
}

/// A 20 by 20 unit room with one FloorPlan, its four walls and room.
fn boxed_room() -> (EditorApp, InstanceId, Vec<InstanceId>) {
    lengths::set(axcenity_core::units::LengthUnit::Units);
    let mut app = EditorApp::new(None);
    let plan = super::super::super::tests::inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    let walls: Vec<InstanceId> = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect();
    (app, plan, walls)
}

fn room_of(app: &EditorApp, plan: InstanceId) -> InstanceId {
    Plan::of(&app.world, plan).unwrap().rooms[0].id
}

fn notes(app: &EditorApp) -> Vec<String> {
    clearances(&app.world)
        .notes
        .into_iter()
        .map(|note| note.text)
        .collect()
}

#[test]
fn a_door_swinging_over_the_stairs_is_marked_but_one_clear_of_them_is_not() {
    let (mut app, plan, walls) = boxed_room();
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 5.0,
    });
    app.viewport.plan.stair_shape = StairShape::Straight;
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(15.0, 4.0),
        end: Vec2::new(15.0, 16.0),
    });
    let clear = notes(&app);
    assert!(
        !clear.iter().any(|text| text.contains("Door swings over")),
        "{clear:?}"
    );
    // Stairs right where the door opens.
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(5.0, 1.5),
        end: Vec2::new(5.0, 14.0),
    });
    let found = clearances(&app.world);
    let note = found
        .notes
        .iter()
        .find(|note| note.text.contains("Door swings over the stairs"))
        .unwrap_or_else(|| panic!("{:?}", found.notes));
    assert!(!note.ok);
    assert!(found.marks.iter().any(|mark| mark.closed && !mark.ok));
}

#[test]
fn two_doors_swinging_into_each_other_are_marked() {
    let (mut app, plan, walls) = boxed_room();
    // Both near the corner at (20, 0), on the two walls that meet there.
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 16.5,
    });
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[1],
        kind: OpeningKind::Door,
        offset: 3.5,
    });
    let found = notes(&app);
    let hits = found
        .iter()
        .filter(|text| text.contains("into another door's swing"))
        .count();
    assert_eq!(hits, 2, "{found:?}");
}

#[test]
fn a_room_says_when_it_has_no_way_in_and_a_bedroom_when_it_has_no_way_out() {
    let (mut app, plan, walls) = boxed_room();
    assert!(
        notes(&app)
            .iter()
            .any(|text| text.contains("No door, opening or window")),
        "{:?}",
        notes(&app)
    );
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[2],
        kind: OpeningKind::Window,
        offset: 10.0,
    });
    let found = notes(&app);
    assert!(
        found
            .iter()
            .any(|text| text.contains("No door or opening into this room")),
        "{found:?}"
    );
    // A bedroom with only an inside door would need its window; with one
    // it's fine.
    let room = room_of(&app, plan);
    app.world.set_name(room, "Bedroom").unwrap();
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let found = notes(&app);
    assert!(
        !found
            .iter()
            .any(|text| text.contains("No door") || text.contains("bedroom")),
        "{found:?}"
    );
}

#[test]
fn a_ceiling_is_measured_from_what_was_built_and_a_low_one_is_named() {
    let (mut app, plan, walls) = boxed_room();
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let room = room_of(&app, plan);
    app.world
        .set_property(room, "Ceiling", Value::Bool(true))
        .unwrap();
    app.generate_frame();
    let built = Plan::of(&app.world, plan).unwrap();
    let height = built.settings.wall_height - built.settings.floor_thickness;
    let expected = format!("Ceiling {}", lengths::text(f64::from(height)));
    let found = notes(&app);
    let note = found
        .iter()
        .find(|text| text.starts_with("Ceiling "))
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(note.starts_with(&expected), "{note} (expected {expected})");
    assert!(!note.contains("Under"), "{note}");
    // Walls 6 units high leave 5 under the ceiling: 1.75 m, under 7 ft.
    app.world
        .set_property(plan, "WallHeight", Value::Number(6.0))
        .unwrap();
    app.generate_frame();
    let found = clearances(&app.world);
    let note = found
        .notes
        .iter()
        .find(|note| note.text.starts_with("Ceiling "))
        .unwrap_or_else(|| panic!("{:?}", found.notes));
    assert!(
        note.text.contains("over most of the floor"),
        "{}",
        note.text
    );
    assert!(!note.ok);
}

#[test]
fn the_limits_are_the_codes_in_units() {
    // 7 ft, 6 ft 8 in and ⅜ in, in units of 0.35 m.
    assert!((units(MIN_CEILING_M) - 6.096).abs() < 1e-3);
    assert!((units(MIN_SERVICE_CEILING_M) - 5.8057).abs() < 1e-3);
    assert!((units(MAX_SPREAD_M) - 0.027_21).abs() < 1e-4);
}

/// The panel over a 1000 by 640 view, saved as `name` when snapshots are
/// asked for, with the checks on and worked out.
fn panel_picture(app: &mut EditorApp, plan: InstanceId, name: &str) -> usize {
    app.overlays.clearances = true;
    app.clearances = Some(ClearanceCache {
        clearances: clearances(&app.world),
        revision: app.world.revision_version(),
        built: Instant::now(),
    });
    app.select_from_viewport(Some(plan));
    let to_review = app.clearances.as_ref().unwrap().to_review();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let size = egui::vec2(1000.0, 640.0);
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let path = std::path::PathBuf::from(folder).join(name);
        crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
            let colors = crate::theme::palette(ui.ctx());
            ui.painter().rect_filled(viewport, 0.0, colors.inset);
            app.floor_plan_panel(ui.ctx(), viewport);
        });
    }
    to_review
}

#[test]
fn the_panels_switch_counts_the_notes_to_review() {
    let mut app = EditorApp::new(None);
    let plan = super::super::super::plan_drawing_tests::two_rooms(&mut app);
    let amber = clearances(&app.world)
        .notes
        .iter()
        .filter(|note| !note.ok)
        .count();
    assert_eq!(
        panel_picture(&mut app, plan, "code-checks-clear.png"),
        amber
    );
    // A room with no way in: one to review.
    let (mut app, plan, _) = boxed_room();
    assert_eq!(panel_picture(&mut app, plan, "code-checks-review.png"), 1);
}
