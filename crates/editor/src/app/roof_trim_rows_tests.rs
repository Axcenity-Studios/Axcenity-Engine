//! The Roof step's trim and flashing rows (`app/roof_trim_rows.rs`): they
//! draw under the Covering row, a choice goes on the roof as one undo step
//! and the roof is made again with it.

use axcenity_core::{ClassName, Color3, Material, Value};
use axcenity_procedural::floor_plan::{RoofTrim, TrimLook, TrimPart};

use super::floor_plan_panel::{Step, show_step};
use super::plan_drawing_tests::{children_of, two_rooms};
use super::*;

/// The materials of the pieces named `name` the plan drew (the gutters
/// themselves are swept models: their hangers are parts).
fn drawn(app: &EditorApp, plan: InstanceId, name: &str) -> Vec<Material> {
    app.world
        .descendants(plan)
        .into_iter()
        .filter_map(|id| app.world.get(id))
        .filter(|i| i.name() == name)
        .filter_map(|i| match i.property("Material") {
            Some(Value::Material(material)) => Some(*material),
            _ => None,
        })
        .collect()
}

fn trim_of(app: &EditorApp, roof: InstanceId) -> String {
    match app.world.get(roof).unwrap().property("Trim") {
        Some(Value::String(text)) => text.clone(),
        other => panic!("no Trim: {other:?}"),
    }
}

#[test]
fn a_trim_choice_goes_on_the_roof_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    assert_eq!(trim_of(&app, roof), "");
    assert!(
        !drawn(&app, plan, "GutterHanger").is_empty()
            && drawn(&app, plan, "GutterHanger")
                .iter()
                .all(|&m| m != Material::Metal),
        "painted gutters as built"
    );

    let mut trim = RoofTrim::default();
    trim.set(
        TrimPart::Gutters,
        Some(TrimLook {
            material: Material::Metal,
            color: Color3::new(0.72, 0.45, 0.2),
            variant: None,
        }),
    );
    app.set_roof_trim(roof, &trim, "Copper Gutters".into(), true);
    assert_eq!(trim_of(&app, roof), trim.text());
    let gutters = drawn(&app, plan, "GutterHanger");
    assert!(
        !gutters.is_empty() && gutters.iter().all(|&m| m == Material::Metal),
        "{gutters:?}"
    );

    // A colour dragged over three frames is one step.
    for shade in [0.3, 0.4, 0.5] {
        trim.set(
            TrimPart::Gutters,
            Some(TrimLook {
                material: Material::Metal,
                color: Color3::new(shade, shade, shade),
                variant: None,
            }),
        );
        app.set_roof_trim(roof, &trim, "Gutters Color".into(), shade == 0.5);
    }
    app.undo();
    assert!(
        trim_of(&app, roof).starts_with("Gutters: Metal 0.72"),
        "{}",
        trim_of(&app, roof)
    );
    app.undo();
    assert_eq!(trim_of(&app, roof), "", "two steps back is as built");
    assert!(
        drawn(&app, plan, "GutterHanger")
            .iter()
            .all(|&m| m != Material::Metal)
    );
}

/// Every text `shape` draws.
fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
        egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
        _ => {}
    }
}

#[test]
fn the_trim_rows_are_under_the_covering_with_each_part_set_apart() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    let mut trim = RoofTrim::default();
    trim.set(
        TrimPart::Flashing,
        Some(TrimLook {
            material: Material::Metal,
            color: Color3::new(0.72, 0.45, 0.2),
            variant: None,
        }),
    );
    app.set_roof_trim(roof, &trim, "Copper Flashing".into(), true);
    app.select_from_viewport(Some(roof));
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 2400.0));
    let ctx = crate::theme::test_context();
    let mut shown = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        };
        show_step(&ctx, Step::Roof);
        let out = crate::theme::run(&ctx, input, |ui| app.floor_plan_panel(ui.ctx(), viewport));
        shown.clear();
        for clipped in &out.shapes {
            texts_in(&clipped.shape, &mut shown);
        }
    }
    let at = |text: &str| {
        shown
            .iter()
            .position(|t| t == text)
            .unwrap_or_else(|| panic!("no {text:?} in {shown:?}"))
    };
    assert!(at("Covering") < at("Trim"));
    assert!(at("Trim") < at("Set parts apart"));
    for tile in ["Painted", "Vinyl", "Metal", "Copper", "Wood"] {
        at(tile);
    }
    // A part set apart opens the fold, and says what it is.
    for part in [
        "Fascia",
        "Rakes",
        "Soffit",
        "Gutters",
        "Flashing",
        "Ridge caps",
    ] {
        assert!(at(part) > at("Set parts apart"), "{part}");
    }
    assert!(
        shown.iter().filter(|t| *t == "Copper").count() >= 2,
        "{shown:?}"
    );
    assert!(
        shown
            .iter()
            .any(|t| t == "As the whole roof" || t == "As built")
    );
}

/// A picture of the Roof step with the trim rows, for review
/// (`AXCENITY_SNAPSHOTS`): copper gutters set apart, the fold open.
#[test]
fn picture_of_the_trim_rows() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    let mut trim = RoofTrim::default();
    trim.set(
        TrimPart::Trim,
        Some(TrimLook {
            material: Material::SmoothPlastic,
            color: Color3::new(0.96, 0.95, 0.9),
            variant: None,
        }),
    );
    trim.set(
        TrimPart::Gutters,
        Some(TrimLook {
            material: Material::Metal,
            color: Color3::new(0.72, 0.45, 0.2),
            variant: None,
        }),
    );
    app.set_roof_trim(roof, &trim, "Copper Gutters".into(), true);
    app.select_from_viewport(Some(roof));
    let size = egui::vec2(560.0, 1500.0);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let path = std::path::PathBuf::from(folder).join("roof-trim-rows.png");
    crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
        show_step(ui.ctx(), Step::Roof);
        // The gutters' tiles shown, as after a click on their Change….
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::new(("roof trim part tiles", "roof trim gutters")),
                true,
            )
        });
        let colors = crate::theme::palette(ui.ctx());
        ui.painter().rect_filled(viewport, 0.0, colors.inset);
        app.floor_plan_panel(ui.ctx(), viewport);
    });
}
