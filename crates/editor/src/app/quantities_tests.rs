//! The Quantities panel and File > Export > Quantities: what it counts
//! follows the world and the plan being edited, and the files it writes
//! are the takeoff in the unit lengths are shown in.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;

/// A new project-less editor with a 20 by 20 room drawn in a floor plan.
fn with_a_room() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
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
    app.history.seal();
    (app, plan)
}

#[test]
fn the_takeoff_follows_the_world_and_the_plan_being_edited() {
    let (mut app, plan) = with_a_room();
    let walls = app.current_quantities().plans[0].walls.len();
    assert_eq!(walls, 4);
    assert_eq!(app.current_quantities().plans[0].rooms.len(), 1);
    // A wall across it is counted on the next look.
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    assert_eq!(app.current_quantities().plans[0].walls.len(), 5);
    // A part outside the plan counts in the whole world, not in the plan.
    let part = inserted(
        &mut app,
        Insertable::Part(axcenity_core::PartType::Block),
        None,
    );
    assert_eq!(app.world.get(part).unwrap().class(), ClassName::Part);
    assert_eq!(app.current_quantities().parts.len(), 1);
    app.quantities.plan_only = true;
    app.selection = vec![plan];
    app.selected = Some(plan);
    assert_eq!(app.quantities_scope(), Some(plan));
    assert!(app.current_quantities().parts.is_empty());
}

#[test]
fn export_writes_csv_and_json_in_the_shown_unit() {
    let (mut app, _) = with_a_room();
    let folder = std::env::temp_dir().join(format!("axcenity-quantities-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let csv = folder.join("house.csv");
    let json = folder.join("house.json");
    lengths::set(LengthUnit::Metres);
    app.write_quantities(QuantitiesFormat::Csv, &csv);
    app.write_quantities(QuantitiesFormat::Json, &json);
    lengths::set(LengthUnit::Units);
    let csv = std::fs::read_to_string(csv).unwrap();
    assert!(csv.contains("Net area (m2)"), "{csv}");
    assert!(csv.contains("Door and window schedule"));
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(json).unwrap()).unwrap();
    assert_eq!(json["unit"], "m");
    assert_eq!(json["plans"][0]["walls"].as_array().unwrap().len(), 4);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn marking_a_phase_splits_the_takeoff_by_phase() {
    let (mut app, plan) = with_a_room();
    assert!(!app.current_quantities().has_phases());
    let wall = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .unwrap();
    app.select_many(vec![wall]);
    app.set_phase(Some(crate::phases::Phase::Demolish));
    let totals = app.current_quantities().phase_totals();
    let walls: Vec<_> = totals.iter().map(|t| (t.phase.name(), t.walls)).collect();
    assert_eq!(walls, [("Existing", 3), ("Demolish", 1)]);

    // The Summary shows them.
    let quantities = app.current_quantities().clone();
    let ctx = crate::theme::test_context();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        quantities_tab(ui, &quantities, QuantitiesTab::Summary);
    });
    out.textures_delta.clear();
    let texts: Vec<String> = super::super::tests::drawn_texts(&out)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert!(
        texts.iter().any(|t| t == "BY RENOVATION PHASE"),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Demolish"), "{texts:?}");
}
