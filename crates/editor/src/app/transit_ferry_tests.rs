//! The Transit panel's ferry route: Ferry route opens it on the ferry,
//! the next slip selected while picking becomes where it sails (one undo
//! step), and the Scene view draws its route on the water, blue when it
//! can sail it and orange, with a mark where, when it can't.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use eframe::egui;

use super::*;

const UNIT: f32 = 0.35;

fn set(app: &mut EditorApp, id: InstanceId, name: &str, value: Value) {
    app.world.set_property(id, name, value).unwrap();
}

pub(super) fn sea(app: &mut EditorApp, at: Vector3, size: Vector3) {
    let sea = app.world.create(ClassName::WaterVolume).unwrap();
    app.world
        .set_parent(sea, Some(app.world.workspace()))
        .unwrap();
    set(app, sea, "Position", Value::Vector3(at));
    set(app, sea, "Size", Value::Vector3(size));
}

/// Two slips 400 m apart across a sea whose surface is at Y 0, facing
/// each other, and a ferry put by the first with nowhere to sail yet.
pub(super) fn harbour(app: &mut EditorApp) -> (InstanceId, [InstanceId; 2]) {
    sea(
        app,
        Vector3::new(0.0, -20.0, 0.0),
        Vector3::new(800.0, 40.0, 2400.0),
    );
    let half = 200.0 / UNIT;
    let mut slip = |z: f32, yaw: f32| {
        let id = app.world.create(ClassName::FerrySlip).unwrap();
        app.world
            .set_parent(id, Some(app.world.workspace()))
            .unwrap();
        let name = super::transit_ferry::next_slip_name(&app.world);
        app.world.set_name(id, name).unwrap();
        set(
            app,
            id,
            "Position",
            Value::Vector3(Vector3::new(0.0, 4.0, z)),
        );
        set(
            app,
            id,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, yaw, 0.0)),
        );
        id
    };
    let slips = [slip(half, 0.0), slip(-half, 180.0)];
    let ferry = app.world.create(ClassName::Ferry).unwrap();
    app.world
        .set_parent(ferry, Some(app.world.workspace()))
        .unwrap();
    set(
        app,
        ferry,
        "Position",
        Value::Vector3(Vector3::new(5.0, 0.0, half - 150.0)),
    );
    (ferry, slips)
}

fn destination(app: &EditorApp, ferry: InstanceId) -> Option<InstanceId> {
    match app.world.get(ferry)?.property("Destination")? {
        Value::Instance(slip) => *slip,
        _ => None,
    }
}

#[test]
fn ferry_route_picks_the_far_slip_from_a_click_and_draws_the_route_blue() {
    let mut app = EditorApp::new(None);
    let (ferry, slips) = harbour(&mut app);
    // Pressed while drawing a line's track, it puts the road tool away.
    app.insert_transit_line(axcenity_procedural::transit::Mode::Metro);
    app.start_drawing_track();
    assert!(app.road_tool.is_some());
    app.insert_ferry_route();
    assert!(app.road_tool.is_none() && !app.transit.drawing_track);
    // Its panel is at the top of Properties (`app/tool_panel.rs`), not a
    // tab of its own.
    assert!(app.transit_in_use());
    assert!(!app.layout.is_open(crate::layout::Pane::Lines));
    assert!(app.transit.ferry.on);
    assert_eq!(app.route_ferry(), Some(ferry), "the only ferry is picked");
    assert_eq!(app.selected, Some(ferry));
    app.follow_ferry_route();
    assert_eq!(app.transit.ferry.view, None, "no route yet");

    // Pick the slip, then a click on the far slip in the Scene view.
    app.transit.ferry.picking = true;
    app.select_from_viewport(Some(slips[1]));
    app.follow_ferry_route();
    assert_eq!(destination(&app, ferry), Some(slips[1]));
    assert!(!app.transit.ferry.picking);
    assert_eq!(app.selected, Some(ferry), "the ferry is selected again");
    let view = app.transit.ferry.view.clone().expect("the route is drawn");
    assert_eq!(view.color, super::transit_ferry::CLEAR);
    assert_eq!(view.legs.len(), 1);
    assert!(view.legs[0].len() > 10);
    assert!(
        view.legs[0].iter().all(|p| p.y.abs() < 0.01),
        "on the water"
    );
    assert_eq!(view.stops.len(), 2, "a mark at each slip");
    assert!(view.stops.iter().all(|s| !s.problem));

    // Without picking, selecting a slip only selects it.
    app.select_from_viewport(Some(slips[0]));
    app.follow_ferry_route();
    assert_eq!(destination(&app, ferry), Some(slips[1]));
    assert_eq!(app.route_ferry(), Some(ferry), "the route keeps its ferry");

    // Picking it was one undo step.
    app.undo();
    assert_eq!(destination(&app, ferry), None);
    app.redo();
    assert_eq!(destination(&app, ferry), Some(slips[1]));

    // A line selected takes the panel back to lines.
    app.insert_transit_line(axcenity_procedural::transit::Mode::Metro);
    assert!(!app.transit.ferry.on);
}

#[test]
fn land_in_the_way_draws_the_route_orange_with_a_mark_where_and_says_why() {
    let mut app = EditorApp::new(None);
    let (ferry, slips) = harbour(&mut app);
    // Water only near each slip, dry land between.
    for sea_id in app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::WaterVolume)
    {
        app.world.destroy(sea_id).unwrap();
    }
    let half = 200.0 / UNIT;
    for z in [half, -half] {
        sea(
            &mut app,
            Vector3::new(0.0, -20.0, z),
            Vector3::new(800.0, 40.0, 500.0),
        );
    }
    set(
        &mut app,
        ferry,
        "Destination",
        Value::Instance(Some(slips[1])),
    );
    app.insert_ferry_route();
    app.follow_ferry_route();
    let view = app.transit.ferry.view.clone().expect("the route is drawn");
    assert_eq!(view.color, super::transit_ferry::BLOCKED);
    let mark = view
        .stops
        .iter()
        .find(|s| s.number == "!")
        .expect("a mark where");
    assert!(mark.problem);
    assert!(mark.at.z.abs() < half - 245.0, "{:?}", mark.at);
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("transit-ferry-land.png");
        crate::snapshot::snapshot(&path, egui::vec2(260.0, 700.0), vec![Vec::new(); 3], |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.lines_pane(ui));
        });
    }
}

/// The panel fits a 260-point column at each step.
#[test]
fn the_ferry_steps_fit_a_narrow_panel() {
    let mut app = EditorApp::new(None);
    let (ferry, slips) = harbour(&mut app);
    app.insert_ferry_route();
    for step in 0..3 {
        match step {
            1 => app.transit.ferry.picking = true,
            2 => {
                app.select_from_viewport(Some(slips[1]));
                app.follow_ferry_route();
                assert_eq!(destination(&app, ferry), Some(slips[1]));
            }
            _ => {}
        }
        let ctx = crate::theme::test_context();
        let mut fit = None;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(260.0, 1400.0),
                )),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                    let room = ui.max_rect();
                    app.lines_pane(ui);
                    fit = Some((ui.min_rect(), room));
                });
            });
        }
        let (used, room) = fit.unwrap();
        assert!(
            used.width() <= room.width() + 0.5,
            "step {step} drew {:?} in {:?}",
            used.size(),
            room.size()
        );
        assert!(app.transit.ferry.on, "still on the ferry route");
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let path =
                std::path::PathBuf::from(folder).join(format!("transit-ferry-step-{step}.png"));
            crate::snapshot::snapshot(&path, egui::vec2(260.0, 700.0), vec![Vec::new(); 3], |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.lines_pane(ui));
            });
        }
    }
}

#[test]
fn new_slips_are_named_slip_1_slip_2_so_a_ferry_says_where_it_sails() {
    let mut app = EditorApp::new(None);
    for _ in 0..2 {
        app.act(Action::Insert {
            what: Insertable::FerrySlip,
            near: None,
        });
    }
    let names: Vec<String> = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::FerrySlip)
        .into_iter()
        .map(|id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    assert_eq!(names, ["Slip 1", "Slip 2"]);
    // A gap is filled first.
    let first = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::FerrySlip)[0];
    app.world.destroy(first).unwrap();
    assert_eq!(super::transit_ferry::next_slip_name(&app.world), "Slip 1");
}
