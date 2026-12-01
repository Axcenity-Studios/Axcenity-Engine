//! The Performance Advisor in the editor: Analyze, a Play test's still
//! parts, and fixes applied as one undo step that leave values changed
//! since alone.

use axcenity_core::Value;

use super::tests::{example, play_for, vector};
use super::*;
use crate::advisor::Rule;

/// Adds `count` lamps casting shadows, each in an anchored part, the
/// first `short` reaching 6 units and the rest 30.
fn add_lamps(app: &mut EditorApp, count: usize, short: usize) -> Vec<InstanceId> {
    let workspace = app.world.workspace();
    let mut lamps = Vec::new();
    for index in 0..count {
        let holder = app.world.create(ClassName::Part).unwrap();
        app.world.set_parent(holder, Some(workspace)).unwrap();
        app.world
            .set_property(holder, "Anchored", Value::Bool(true))
            .unwrap();
        let lamp = app.world.create(ClassName::PointLight).unwrap();
        app.world.set_parent(lamp, Some(holder)).unwrap();
        app.world
            .set_property(lamp, "Shadows", Value::Bool(true))
            .unwrap();
        let range = if index < short { 6.0 } else { 30.0 };
        app.world
            .set_property(lamp, "Range", Value::Number(range))
            .unwrap();
        lamps.push(lamp);
    }
    lamps
}

fn shadows(app: &EditorApp, id: InstanceId) -> Option<Value> {
    app.world.get(id)?.property("Shadows").cloned()
}

#[test]
fn a_lamp_fix_is_one_undo_step_and_skips_what_changed_since() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let lamps = add_lamps(&mut app, 10, 3);
    app.analyze_performance();
    let found = app
        .advisor
        .findings()
        .iter()
        .find(|finding| finding.rule == Rule::ShadowLamps)
        .cloned()
        .expect("10 lamps cast shadows");
    let fix = found.fix.clone().expect("3 reach 6 units");
    assert_eq!(fix.changes.len(), 3);

    let steps = app.history.undo_labels().len();
    app.apply_advice(std::slice::from_ref(&fix));
    assert_eq!(app.history.undo_labels().len(), steps + 1, "one undo step");
    assert_eq!(app.history.undo_label(), Some(fix.label.as_str()));
    for &lamp in &lamps[..3] {
        assert_eq!(shadows(&app, lamp), Some(Value::Bool(false)));
    }
    assert_eq!(shadows(&app, lamps[3]), Some(Value::Bool(true)), "30 units");
    assert_eq!(app.advisor.applied_label(), Some(fix.label.as_str()));

    app.undo();
    for &lamp in &lamps[..3] {
        assert_eq!(shadows(&app, lamp), Some(Value::Bool(true)));
    }

    // A value changed by hand since Analyze isn't touched.
    app.analyze_performance();
    let fix = app
        .advisor
        .findings()
        .iter()
        .find_map(|finding| finding.fix.clone())
        .unwrap();
    app.world
        .set_property(lamps[1], "Shadows", Value::Bool(false))
        .unwrap();
    app.apply_advice(std::slice::from_ref(&fix));
    assert!(
        app.output
            .lines()
            .iter()
            .any(|line| line.text.contains("left 1 value alone")),
        "lamp 1 was turned off by hand since"
    );
    assert_eq!(shadows(&app, lamps[0]), Some(Value::Bool(false)));
    assert_eq!(shadows(&app, lamps[2]), Some(Value::Bool(false)));
}

#[test]
fn fixes_wait_for_stop() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let lamps = add_lamps(&mut app, 10, 2);
    app.analyze_performance();
    let fix = app
        .advisor
        .findings()
        .iter()
        .find_map(|finding| finding.fix.clone())
        .unwrap();
    app.play();
    app.apply_advice(&[fix]);
    app.stop();
    assert_eq!(shadows(&app, lamps[0]), Some(Value::Bool(true)));
}

#[test]
fn a_play_test_finds_the_parts_that_never_moved() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let workspace = app.world.workspace();
    // Nothing falls, so a loose part left alone stays put.
    app.world
        .set_property(workspace, "Gravity", Value::Number(0.0))
        .unwrap();
    let crate_part = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(crate_part, Some(workspace)).unwrap();
    app.world
        .set_property(crate_part, "Anchored", Value::Bool(false))
        .unwrap();
    app.world
        .set_property(crate_part, "Position", vector(200.0, 50.0, 200.0))
        .unwrap();
    app.analyze_performance();
    assert!(
        app.advisor
            .notes()
            .iter()
            .any(|note| note.contains("No Play test")),
        "{:?}",
        app.advisor.notes()
    );

    app.play();
    play_for(&mut app, 6.0);
    app.stop();
    app.analyze_performance();
    let still = app
        .advisor
        .findings()
        .iter()
        .find(|finding| finding.rule == Rule::StillParts)
        .cloned()
        .unwrap_or_else(|| panic!("{:?}", app.advisor.findings()));
    assert!(still.instances.contains(&crate_part), "{still:?}");
    let fix = still.fix.unwrap();
    app.apply_advice(std::slice::from_ref(&fix));
    assert_eq!(
        app.world.get(crate_part).unwrap().property("Anchored"),
        Some(&Value::Bool(true))
    );
    app.undo();
    assert_eq!(
        app.world.get(crate_part).unwrap().property("Anchored"),
        Some(&Value::Bool(false))
    );
}
