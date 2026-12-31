//! A bus line round a town block: it loops by itself once its last stop
//! comes back near its first, its stops' other sides taken off in the
//! same undo step; Turn back puts them back as one step, and turning back
//! the buses drive round the block rather than into a dead end to turn.

use crate::viewport::line_tool::LineToolAction;
use axcenity_core::{ClassName, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::{self, Mode};
use axcenity_render::glam::Vec3;

use super::*;

/// A town street from `a` to `b` (x, z).
fn street(app: &mut EditorApp, a: (f32, f32), b: (f32, f32)) {
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for (x, z) in [a, b] {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::Street.properties() {
        app.world.set_property(path, name, value).unwrap();
    }
}

/// Four streets round a block 600 units across, crossing at its corners
/// and going on a little past them (dead ends).
fn block(app: &mut EditorApp) {
    street(app, (-150.0, 0.0), (750.0, 0.0));
    street(app, (-150.0, 600.0), (750.0, 600.0));
    street(app, (0.0, -150.0), (0.0, 750.0));
    street(app, (600.0, -150.0), (600.0, 750.0));
}

fn turns(found: &transit::LineRoute) -> usize {
    found
        .route
        .as_ref()
        .map_or(usize::MAX, |r| r.legs.iter().map(|l| l.turns.len()).sum())
}

#[test]
fn a_bus_line_round_a_block_loops_by_itself_its_stops_on_one_side() {
    let mut app = EditorApp::new(None);
    block(&mut app);
    app.insert_transit_line(Mode::Bus);
    let line = app.edited_line().expect("the new line is selected");
    let add = |app: &mut EditorApp, x: f32, z: f32| {
        app.line_tool_action(LineToolAction::AddStop(Vec3::new(x, 0.0, z)));
    };
    add(&mut app, 300.0, 12.0);
    add(&mut app, 588.0, 300.0);
    let looped = |app: &EditorApp| transit::LineSettings::of(&app.world, line).unwrap().looped;
    assert!(!looped(&app), "two stops: out and back");
    assert_eq!(
        transit::stops_of(&app.world, line).len(),
        4,
        "each with its other side"
    );
    // A third round the block: turning back, a bus would have to turn
    // round in a dead end past a corner (one block gives no way round),
    // so it loops.
    add(&mut app, 300.0, 588.0);
    assert!(looped(&app), "the line loops by itself");
    let stops = transit::stops_of(&app.world, line);
    assert_eq!(stops.len(), 3, "a loop calls at one side only");
    let found = transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(turns(&found), 0, "round the block, no turning round");
    assert_eq!(found.route.as_ref().unwrap().legs.len(), 1, "one leg round");
    // The stop and the loop were one step.
    app.undo();
    assert!(!looped(&app));
    assert_eq!(transit::stops_of(&app.world, line).len(), 4);
    app.redo();
    assert_eq!(transit::stops_of(&app.world, line).len(), 3);
    // The fourth, on round: still a loop, one side.
    add(&mut app, 12.0, 300.0);
    assert!(looped(&app));
    assert_eq!(transit::stops_of(&app.world, line).len(), 4);

    // Pointing at Turn back shows that way; picking it is one step, and
    // puts the other sides back.
    assert!(
        !app.ends_route(line, false).is_empty(),
        "the way back is drawn"
    );
    app.set_line_ends(line, false);
    assert!(!looped(&app));
    let stops = transit::stops_of(&app.world, line);
    assert_eq!(stops.len(), 8, "each stop has its other side again");
    assert_eq!(transit::bus_calls(&app.world, &stops).len(), 4);
    let found = transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    // Picked by hand: another stop doesn't make it loop.
    add(&mut app, 450.0, 12.0);
    assert_eq!(transit::stops_of(&app.world, line).len(), 10);
    assert!(!looped(&app));
    app.undo();
    app.undo();
    assert!(looped(&app), "one step back");
    assert_eq!(transit::stops_of(&app.world, line).len(), 4);
}

#[test]
fn turning_back_a_bus_drives_round_a_block_rather_than_into_a_dead_end() {
    let mut app = EditorApp::new(None);
    // Two blocks by two, the streets going on a little past the edge.
    for k in [0.0, 600.0, 1200.0] {
        street(&mut app, (-150.0, k), (1350.0, k));
        street(&mut app, (k, -150.0), (k, 1350.0));
    }
    app.insert_transit_line(Mode::Bus);
    let line = app.edited_line().unwrap();
    for x in [300.0, 900.0] {
        app.line_tool_action(LineToolAction::AddStop(Vec3::new(x, 0.0, -12.0)));
    }
    assert!(!transit::LineSettings::of(&app.world, line).unwrap().looped);
    let found = transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(
        turns(&found),
        0,
        "round a block at each end, never into a dead end"
    );
}

#[test]
fn a_bus_stop_is_never_added_beside_one_already_there() {
    let mut app = EditorApp::new(None);
    block(&mut app);
    app.insert_transit_line(Mode::Bus);
    let line = app.edited_line().expect("the new line is selected");
    let add = |app: &mut EditorApp, x: f32, z: f32| {
        app.line_tool_action(LineToolAction::AddStop(Vec3::new(x, 0.0, z)));
    };
    // Beside the corner, so it slides along clear of the crossing ...
    add(&mut app, 30.0, 12.0);
    let first = transit::stops_of(&app.world, line);
    assert!(!first.is_empty());
    // ... to about where the next click is: refused, saying so.
    let at = |id: InstanceId| match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(p)) => Vec3::new(p.x, p.y, p.z),
        _ => panic!("a stop has a position"),
    };
    let slid = at(first[0]);
    add(&mut app, slid.x + 10.0, 12.0);
    assert_eq!(transit::stops_of(&app.world, line), first, "no stop beside Stop 1");
    // Further along, it's added.
    add(&mut app, 300.0, 12.0);
    assert!(transit::stops_of(&app.world, line).len() > first.len());
}
