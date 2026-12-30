//! A ferry route's first steps, bar and status words (2026-12-30, the
//! metro and ferry walk): Insert ▸ Ferry docks a new ferry at once, or
//! puts it on the water looked at, or says why not; the bar and the
//! Console follow the route; the Ferries page opens it; with no water,
//! step 1 says so and Add water opens the water tool.

use axcenity_core::{ClassName, Value, Vector3};
use axcenity_procedural::ferry::placed;
use axcenity_render::glam::Vec3;

use super::transit_ferry_tests::{harbour, sea};
use super::*;

fn newest(app: &EditorApp) -> String {
    app.output
        .lines()
        .last()
        .map(|l| l.text.clone())
        .unwrap_or_default()
}

fn insert_ferry(app: &mut EditorApp) {
    app.act(Action::Insert {
        what: Insertable::Ferry,
        near: None,
    });
}

fn ferries(app: &EditorApp) -> Vec<axcenity_core::InstanceId> {
    app.world.all_of(ClassName::Ferry).collect()
}

/// The walk's stuck point: looking at the water off a slip, Insert a
/// ferry put it 29 m up over the quay, around the camera, undocked.
#[test]
fn a_ferry_inserted_with_a_free_slip_lies_in_its_berth_at_once() {
    let mut app = EditorApp::new(None);
    let (first, slips) = harbour(&mut app);
    // The harbour's own ferry lies at the first slip; take it away.
    app.world.destroy(first).unwrap();
    app.viewport
        .look_at(Vec3::new(0.0, 40.0, 700.0), Vec3::new(0.0, 0.0, 500.0));
    insert_ferry(&mut app);
    let made = ferries(&app);
    assert_eq!(made.len(), 1);
    let slip = placed::docked_at(&app.world, made[0]);
    assert!(slip.is_some(), "docked at once");
    // A second ferry goes to the other slip, the one no ferry lies at.
    insert_ferry(&mut app);
    let made = ferries(&app);
    assert_eq!(made.len(), 2);
    let docked: Vec<_> = made
        .iter()
        .filter_map(|&f| placed::docked_at(&app.world, f))
        .collect();
    assert_eq!(docked.len(), 2, "both docked");
    assert!(docked.contains(&slips[0]) && docked.contains(&slips[1]));
}

#[test]
fn with_no_slip_a_ferry_goes_on_the_water_looked_at_and_with_no_water_nowhere() {
    let mut app = EditorApp::new(None);
    // Nothing to sail on: nothing is put in, and the reason is said.
    app.viewport
        .look_at(Vec3::new(0.0, 60.0, 300.0), Vec3::new(0.0, 0.0, 0.0));
    insert_ferry(&mut app);
    assert!(ferries(&app).is_empty(), "never around the camera");
    assert!(
        app.toasts.texts().iter().any(|t| t.contains("no water")),
        "{:?}",
        app.toasts.texts()
    );
    // A sea, its surface at Y 0: the ferry goes where the aim meets it.
    sea(
        &mut app,
        Vector3::new(0.0, -20.0, 0.0),
        Vector3::new(1600.0, 40.0, 1600.0),
    );
    insert_ferry(&mut app);
    let made = ferries(&app);
    assert_eq!(made.len(), 1);
    let at = app
        .world
        .get(made[0])
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    assert!(at.y.abs() < 0.5, "on the water: {at:?}");
    assert!(at.z < 200.0, "out where the camera looks: {at:?}");
}

#[test]
fn the_ferry_bar_and_the_status_bar_follow_the_route() {
    let mut app = EditorApp::new(None);
    let (ferry, slips) = harbour(&mut app);
    app.insert_ferry_route();
    app.follow_ferry_route();
    assert!(app.ferry_bar_shows());
    assert!(!app.transit_bar_shows(), "not a line's bar too");
    assert_eq!(app.ferry_at().step(), 2);
    assert!(
        newest(&app).contains("press Pick the slip"),
        "{}",
        newest(&app)
    );
    app.transit.ferry.picking = true;
    app.follow_ferry_route();
    // The status bar's words come with a project open.
    super::tests::with_big_stack(|| {
        let folder = super::tests::copy_of_example("part", "ferry-bar");
        let mut open = EditorApp::new(Some(&folder));
        open.transit.ferry.on = true;
        open.transit.ferry.picking = true;
        // With the ferry (anything) selected, as it is while picking.
        let workspace = open.world.workspace();
        let first = open.world.get(workspace).unwrap().children()[0];
        open.selected = Some(first);
        open.selection = vec![first];
        assert_eq!(
            open.situation(),
            Some(super::next_step::Situation::PickSlip),
            "the status bar says to click the far slip"
        );
    });
    app.select_from_viewport(Some(slips[1]));
    app.follow_ferry_route();
    assert_eq!(app.ferry_at().step(), 3);
    assert!(
        newest(&app).contains("sails to Slip 2: press Play"),
        "{}",
        newest(&app)
    );
    let lines = app.output.lines().len();
    app.follow_ferry_route();
    assert_eq!(app.output.lines().len(), lines, "said once");
    // The bar draws, Play in it.
    let ctx = crate::theme::test_context();
    let scene = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        app.ferry_pill(ui.ctx(), scene)
    });
    out.textures_delta.clear();
    assert_eq!(app.route_ferry(), Some(ferry));
}

#[test]
fn the_ferries_page_with_nothing_selected_opens_the_route_steps() {
    use crate::ribbon_tabs::{ActiveTab, BuiltInTab};
    let mut app = EditorApp::new(None);
    let (ferry, _) = harbour(&mut app);
    app.selected = None;
    app.ribbon_tabs
        .set_active(ActiveTab::BuiltIn(BuiltInTab::Ferries));
    app.follow_ferry_route();
    assert!(app.transit.ferry.on && app.transit_in_use());
    assert_eq!(app.route_ferry(), Some(ferry));
    // Another page puts it back.
    app.ribbon_tabs
        .set_active(ActiveTab::BuiltIn(BuiltInTab::Buses));
    app.transit.ferry.current = None;
    app.follow_ferry_route();
    assert!(!app.transit.ferry.on);
}

#[test]
fn with_no_water_step_one_says_so_and_add_water_opens_the_water_tool() {
    let mut app = EditorApp::new(None);
    app.insert_ferry_route();
    app.follow_ferry_route();
    assert!(!app.ferry_at().water);
    assert!(newest(&app).contains("needs water"), "{}", newest(&app));
    // No terrain here: a block of water is put in.
    app.open_water_tool();
    assert!(app.ferry_at().water, "water now");
}

/// The re-walk: Pick the slip pressed with the far slip just put in (so
/// still selected) set the route at once, which saves a click; but the
/// slip the ferry lies at, selected, must never become where it sails.
#[test]
fn pick_the_slip_takes_a_selected_far_slip_but_never_the_one_it_lies_at() {
    let mut app = EditorApp::new(None);
    let (ferry, slips) = harbour(&mut app);
    app.insert_ferry_route();
    app.follow_ferry_route();
    let lies = placed::docked_at(&app.world, ferry).expect("docked");
    let far = slips.into_iter().find(|&s| s != lies).unwrap();
    let destination = |app: &EditorApp| match app.world.get(ferry).unwrap().property("Destination")
    {
        Some(Value::Instance(slip)) => *slip,
        _ => None,
    };
    app.select_from_viewport(Some(lies));
    app.transit.ferry.picking = true;
    app.follow_ferry_route();
    assert!(app.transit.ferry.picking, "still picking");
    assert_eq!(destination(&app), None);
    app.select_from_viewport(Some(far));
    app.follow_ferry_route();
    assert!(!app.transit.ferry.picking);
    assert_eq!(destination(&app), Some(far));
}

/// Coordinator 2026-12-30: Play for a ferry starts the camera on the
/// slip it lies at, at standing height, looking at the ship, as a
/// train line's Play does on its platform; not high over the sea.
#[test]
fn a_ferrys_play_starts_the_camera_on_its_slip_looking_at_the_ship() {
    let mut app = EditorApp::new(None);
    let (ferry, _) = harbour(&mut app);
    app.insert_ferry_route();
    app.follow_ferry_route();
    let slip = placed::docked_at(&app.world, ferry).expect("docked");
    let (eye, target) = app.sail_watch_spot().expect("a place to watch from");
    let (ship, _) = placed::berth(&app.world, slip).unwrap();
    let hinge = app.world.get(slip).unwrap().property("Position").cloned();
    let Some(Value::Vector3(hinge)) = hinge else {
        panic!("slip position");
    };
    let up = eye.y - hinge.y;
    assert!(up > 4.0 && up < 6.0, "eye height over the quay: {up}");
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let ship = ship.as_vec3();
    assert!(
        flat(target).distance(flat(ship)) < 0.01,
        "looks at the ship"
    );
    assert!(
        flat(eye).distance(flat(Vec3::new(hinge.x, 0.0, hinge.z))) < 40.0,
        "on the quay by the slip: {eye:?}"
    );
}
