//! Your own floor plan presets: Save as Preset writes a file in the
//! project, its card builds the selection or the tool's next ones that
//! way, each one undo step, and a style keeps a whole building's look.

use axcenity_core::{ClassName, Color3, InstanceId, Value};
use axcenity_procedural::floor_plan::STYLES;
use axcenity_render::glam::Vec2;

use super::plan_drawing_tests::{children_of, two_rooms};
use super::plan_presets::{
    FOLDER, SavedAsk, SavedKind, file_name, parse_preset, preset_json, read_folder,
};
use super::tests::copy_of_example;
use super::*;
use crate::properties::Edit;
use crate::viewport::floor_plan::{PlanAction, PlanTool};

/// An editor on a copy of the `part` sample, with two rooms, two doors and
/// a window drawn.
fn project_with_rooms(test: &str) -> (EditorApp, InstanceId) {
    let folder = copy_of_example("part", test);
    let mut app = EditorApp::new(Some(&folder));
    let plan = two_rooms(&mut app);
    (app, plan)
}

fn openings(app: &EditorApp, plan: InstanceId, kind: &str) -> Vec<InstanceId> {
    children_of(app, plan, ClassName::PlanOpening)
        .into_iter()
        .filter(|&id| {
            matches!(app.world.get(id).unwrap().property("Kind"),
                Some(Value::EnumItem(item)) if item.item == kind)
        })
        .collect()
}

fn number(app: &EditorApp, id: InstanceId, name: &str) -> f64 {
    match app.world.get(id).unwrap().property(name) {
        Some(Value::Number(n)) => *n,
        other => panic!("{name} is {other:?}"),
    }
}

fn preset_folder(app: &EditorApp) -> std::path::PathBuf {
    app.project.as_ref().unwrap().folder.join(FOLDER)
}

#[test]
fn a_saved_door_preset_builds_another_door_and_the_next_new_one() {
    let (mut app, plan) = project_with_rooms("plan-preset-door");
    let doors = openings(&app, plan, "Door");
    assert_eq!(doors.len(), 2);
    // Make the first door wider, glazed and blue, then save it.
    app.apply(doors[0], Edit::Property("Width", Value::Number(5.0)));
    app.apply(doors[0], Edit::Property("Glazed", Value::Bool(true)));
    let blue = Value::Color3(Color3::new(0.1, 0.2, 0.6));
    app.apply(doors[0], Edit::Property("LeafColor", blue.clone()));
    app.history.seal();
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Door,
        from: doors[0],
        name: "  Blue Front Door ".to_owned(),
    });
    let file = preset_folder(&app).join("door-blue-front-door.json");
    assert!(file.exists(), "saved in the project's presets folder");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"name\": \"Blue Front Door\""), "{text}");
    // Where it stands isn't kept.
    assert!(!text.contains("\"Offset\"") && !text.contains("\"Wall\""));
    let saved: Vec<_> = app.plan_presets.of_kind(SavedKind::Door).cloned().collect();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "Blue Front Door");

    // Its card builds the other door that way, as one undo step.
    let before = app.history.undo_label().map(str::to_owned);
    app.do_saved_ask(SavedAsk::Apply {
        file: file.clone(),
        ids: vec![doors[1]],
    });
    app.history.seal();
    let other = app.world.get(doors[1]).unwrap();
    assert_eq!(number(&app, doors[1], "Width"), 5.0);
    assert_eq!(other.property("Glazed"), Some(&Value::Bool(true)));
    assert_eq!(other.property("LeafColor"), Some(&blue));
    let label = app.history.undo_label().unwrap().to_owned();
    assert!(label.ends_with("Blue Front Door"), "{label}");
    app.undo();
    assert_eq!(number(&app, doors[1], "Width"), 2.95);
    assert_eq!(app.history.undo_label().map(str::to_owned), before);

    // Saving picked it for the Door tool: the next door is built so.
    let wall = app.world.get(doors[1]).unwrap().property("Wall").cloned();
    let Some(Value::Instance(Some(wall))) = wall else {
        panic!("a door is in a wall");
    };
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall,
        kind: axcenity_procedural::floor_plan::OpeningKind::Door,
        offset: 4.0,
    });
    let new = app.selected.unwrap();
    assert_eq!(number(&app, new, "Width"), 5.0);
    assert_eq!(
        app.world.get(new).unwrap().property("LeafColor"),
        Some(&blue)
    );
    assert_eq!(number(&app, new, "Offset"), 4.0, "placed where clicked");
    // Picking the tool's own preset again builds plain doors.
    app.do_saved_ask(SavedAsk::ForNew {
        kind: SavedKind::Door,
        file: None,
    });
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall,
        kind: axcenity_procedural::floor_plan::OpeningKind::Door,
        offset: 14.0,
    });
    assert_eq!(number(&app, app.selected.unwrap(), "Width"), 2.95);

    // Deleting it removes the file and the card.
    app.do_saved_ask(SavedAsk::Delete(file.clone()));
    assert!(!file.exists());
    assert_eq!(app.plan_presets.of_kind(SavedKind::Door).count(), 0);
}

#[test]
fn saving_under_the_same_name_replaces_the_preset() {
    let (mut app, plan) = project_with_rooms("plan-preset-replace");
    let window = openings(&app, plan, "Window")[0];
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Window,
        from: window,
        name: "Wide".to_owned(),
    });
    app.apply(window, Edit::Property("Width", Value::Number(7.0)));
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Window,
        from: window,
        name: "wide".to_owned(),
    });
    let saved: Vec<_> = app.plan_presets.of_kind(SavedKind::Window).collect();
    assert_eq!(saved.len(), 1, "one preset of that name");
    assert_eq!(saved[0].name, "wide");
    let width = saved[0]
        .values_for(ClassName::PlanOpening)
        .iter()
        .find(|(n, _)| *n == "Width")
        .map(|(_, v)| v.clone());
    assert_eq!(width, Some(Value::Number(7.0)));
    assert_eq!(std::fs::read_dir(preset_folder(&app)).unwrap().count(), 1);
}

#[test]
fn a_saved_style_gives_another_building_its_look() {
    let (mut app, plan) = project_with_rooms("plan-preset-style");
    app.add_plan_roof(plan);
    app.history.seal();
    app.apply_plan_style(plan, &STYLES[0]);
    app.history.seal();
    let look = |app: &EditorApp| -> Vec<Option<Value>> {
        let window = openings(app, plan, "Window")[0];
        let roof = children_of(app, plan, ClassName::PlanRoof)[0];
        let plan_i = app.world.get(plan).unwrap();
        vec![
            plan_i.property("WallMaterial").cloned(),
            plan_i.property("TrimColor").cloned(),
            app.world.get(roof).unwrap().property("Shape").cloned(),
            app.world
                .get(window)
                .unwrap()
                .property("WindowType")
                .cloned(),
        ]
    };
    let first_look = look(&app);
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Style,
        from: plan,
        name: "Our House".to_owned(),
    });
    let saved = app
        .plan_presets
        .of_kind(SavedKind::Style)
        .next()
        .unwrap()
        .clone();
    // It keeps the plan's, the roof's, a window's and a room's settings.
    for class in [
        ClassName::FloorPlan,
        ClassName::PlanRoof,
        ClassName::PlanOpening,
        ClassName::PlanRoom,
    ] {
        assert!(!saved.values_for(class).is_empty(), "{class:?}");
    }
    // Another style changes the look; ours puts it back in one step, and
    // leaves the doors alone.
    let door_width = number(&app, openings(&app, plan, "Door")[0], "Width");
    app.apply_plan_style(plan, &STYLES[STYLES.len() - 1]);
    app.history.seal();
    assert_ne!(look(&app), first_look);
    app.do_saved_ask(SavedAsk::Apply {
        file: saved.file.clone(),
        ids: vec![plan],
    });
    app.history.seal();
    assert_eq!(look(&app), first_look);
    assert_eq!(
        number(&app, openings(&app, plan, "Door")[0], "Width"),
        door_width
    );
    assert!(app.history.undo_label().unwrap().ends_with("Our House"));
    app.undo();
    assert_ne!(look(&app), first_look);
}

#[test]
fn a_saved_stair_preset_builds_new_stairs() {
    let (mut app, plan) = project_with_rooms("plan-preset-stairs");
    app.viewport.plan.tool = PlanTool::Stairs;
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(4.0, 4.0),
        end: Vec2::new(4.0, 14.0),
    });
    app.history.seal();
    let stair = app.selected.unwrap();
    app.apply(stair, Edit::Property("Width", Value::Number(6.0)));
    app.apply(stair, Edit::Property("Solid", Value::Bool(false)));
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Stairs,
        from: stair,
        name: "Open Stairs".to_owned(),
    });
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(24.0, 4.0),
        end: Vec2::new(24.0, 12.0),
    });
    let new = app.selected.unwrap();
    assert_ne!(new, stair);
    assert_eq!(number(&app, new, "Width"), 6.0);
    assert_eq!(
        app.world.get(new).unwrap().property("Solid"),
        Some(&Value::Bool(false))
    );
    // Its ends are where it was drawn, not the saved stair's.
    assert_eq!(
        app.world.get(new).unwrap().property("Start"),
        Some(&Value::Vector2(axcenity_core::Vector2::new(24.0, 4.0)))
    );
}

#[test]
fn a_preset_file_reads_back_and_drops_what_it_should_not_set() {
    let values = vec![(
        ClassName::PlanOpening,
        vec![
            ("Width", Value::Number(3.5)),
            ("Glazed", Value::Bool(true)),
            ("LeafColor", Value::Color3(Color3::new(1.0, 0.5, 0.0))),
        ],
    )];
    let mut text = preset_json("Odd", SavedKind::Door, &values);
    let file = std::path::Path::new("door-odd.json");
    let read = parse_preset(&text, file).unwrap();
    assert_eq!(read.values, values);
    assert_eq!(read.kind, SavedKind::Door);
    // A hand-edited file's placement and unknown names are dropped.
    text = text.replace(
        "\"Width\": 3.5",
        "\"Width\": 3.5, \"Offset\": 2, \"Nonsense\": 1",
    );
    assert_eq!(parse_preset(&text, file).unwrap().values, values);
    // A newer format, or no kind, is refused.
    assert!(parse_preset(&text.replace("\"format\": 1", "\"format\": 9"), file).is_err());
    assert!(parse_preset(&text.replace("\"Door\"", "\"Lamp\""), file).is_err());
    assert_eq!(
        file_name(SavedKind::Window, "Big / Bay!"),
        "window-big-bay.json"
    );
    assert_eq!(file_name(SavedKind::Style, "  "), "style-preset.json");
    assert!(read_folder(std::path::Path::new("/no/such/folder")).is_empty());
}

#[test]
fn without_a_project_nothing_is_saved() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let window = children_of(&app, plan, ClassName::PlanOpening)[2];
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Window,
        from: window,
        name: "Nowhere".to_owned(),
    });
    assert_eq!(app.plan_presets.of_kind(SavedKind::Window).count(), 0);
}

/// The panel with your own presets beside the built-in ones (pictures for
/// review with `AXCENITY_SNAPSHOTS`).
#[test]
fn the_panel_shows_your_presets_beside_the_built_in_ones() {
    let (mut app, plan) = project_with_rooms("plan-preset-panel");
    let doors = openings(&app, plan, "Door");
    app.apply(doors[0], Edit::Property("Width", Value::Number(6.0)));
    app.apply(doors[0], Edit::Property("Leaves", Value::Number(2.0)));
    app.apply(doors[0], Edit::Property("Glazed", Value::Bool(true)));
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Door,
        from: doors[0],
        name: "Garden Doors".to_owned(),
    });
    app.add_plan_roof(plan);
    app.do_saved_ask(SavedAsk::Save {
        kind: SavedKind::Style,
        from: plan,
        name: "Our Look".to_owned(),
    });
    app.history.seal();
    let size = egui::vec2(1000.0, 680.0);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let shoot = |app: &mut EditorApp, name: &str, step: Option<super::floor_plan_panel::Step>| {
        let folder = std::env::var_os("AXCENITY_SNAPSHOTS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let mut first = true;
        crate::snapshot::snapshot(&folder.join(name), size, vec![Vec::new(); 3], |ui| {
            if first {
                app.floor_plan_panel(ui.ctx(), viewport);
                if let Some(step) = step {
                    super::floor_plan_panel::show_step(ui.ctx(), step);
                }
                first = false;
            }
            let colors = crate::theme::palette(ui.ctx());
            ui.painter().rect_filled(viewport, 0.0, colors.inset);
            app.floor_plan_panel(ui.ctx(), viewport);
        });
    };
    app.viewport.plan.tool = PlanTool::Select;
    app.select_from_viewport(Some(doors[1]));
    shoot(&mut app, "plan-presets-door-selected.png", None);
    app.viewport.plan.tool = PlanTool::Door;
    shoot(&mut app, "plan-presets-door-tool.png", None);
    app.viewport.plan.tool = PlanTool::Select;
    app.select_from_viewport(Some(plan));
    shoot(
        &mut app,
        "plan-presets-styles.png",
        Some(super::floor_plan_panel::Step::Finishes),
    );
}
