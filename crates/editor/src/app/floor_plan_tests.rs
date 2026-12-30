//! World building in the editor: Insert a Floor Plan, draw walls (rooms
//! come with the spaces they close), drag a corner, cut a door, and Bake,
//! each one undo step.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::properties::Edit;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use axcenity_procedural::floor_plan::{OpeningKind, PRESETS, Plan, STYLES};

use super::floor_plans::OpeningChange;

fn children_of(app: &EditorApp, plan: InstanceId, class: ClassName) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == class)
        .collect()
}

fn square(app: &mut EditorApp, plan: InstanceId) {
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
}

#[test]
fn an_inserted_floor_plan_is_edited_with_the_wall_tool_picked() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let instance = app.world.get(plan).unwrap();
    assert_eq!(instance.class(), ClassName::FloorPlan);
    assert_eq!(instance.name(), "Floor Plan");
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    assert_eq!(app.floor_plan_editing(), Some(plan));
    assert_eq!(app.viewport.plan.tool, PlanTool::Wall);
}

#[test]
fn a_room_of_walls_is_one_step_with_its_floor_and_a_wall_across_it_adds_a_room() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.history.seal();
    square(&mut app, plan);
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    assert_eq!(rooms.len(), 1);
    // The room made its floor, and the walls their parts.
    assert_eq!(app.world.get(rooms[0]).unwrap().children().len(), 1);
    assert_eq!(app.history.undo_label(), Some("Add 4 Walls"));
    // A wall across it splits it: the new half gets a room too.
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Wall"));
    assert_eq!(children_of(&app, plan, ClassName::PlanRoom).len(), 2);
    app.undo();
    assert_eq!(children_of(&app, plan, ClassName::PlanRoom).len(), 1);
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
    app.undo();
    assert!(children_of(&app, plan, ClassName::PlanWall).is_empty());
    assert!(children_of(&app, plan, ClassName::PlanRoom).is_empty());
}

fn end(app: &EditorApp, id: InstanceId, name: &str) -> Option<Value> {
    app.world.get(id).unwrap().property(name).cloned()
}

#[test]
fn dragging_a_corner_moves_every_wall_end_there_as_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for x in [22.0, 25.0, 30.0] {
        app.plan_action(PlanAction::SetEnds(vec![
            ((walls[0], false), Vec2::new(x, 0.0)),
            ((walls[1], true), Vec2::new(x, 0.0)),
        ]));
    }
    app.history.seal();
    assert_eq!(
        end(&app, walls[0], "End"),
        Some(Value::Vector2(axcenity_core::Vector2::new(30.0, 0.0)))
    );
    assert_eq!(
        end(&app, walls[1], "Start"),
        Some(Value::Vector2(axcenity_core::Vector2::new(30.0, 0.0)))
    );
    assert_eq!(app.history.undo_label(), Some("Move Corner"));
    app.undo();
    assert_eq!(
        end(&app, walls[0], "End"),
        Some(Value::Vector2(axcenity_core::Vector2::new(20.0, 0.0)))
    );
}

#[test]
fn pushing_a_rooms_wall_out_is_one_move_room_wall_step_and_its_corners_follow() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    // The wall along X = 20 (its arrow points out, +X), dragged out over
    // three frames as its arrow sends it, each from the plan as it was.
    let read = axcenity_procedural::floor_plan::Plan::of(&app.world, plan).unwrap();
    let east = read
        .walls
        .iter()
        .find(|w| w.start.x == 20.0 && w.end.x == 20.0)
        .unwrap()
        .clone();
    for by in [1.0, 3.0, 4.0] {
        let moves = axcenity_procedural::plan_faces::side_moved(&read, &east, Vec2::X * by);
        app.plan_action(PlanAction::MoveRoomWall(moves));
    }
    app.history.seal();
    let x = |app: &EditorApp, id, name| match end(app, id, name) {
        Some(Value::Vector2(v)) => v.x,
        other => panic!("{other:?}"),
    };
    assert_eq!(x(&app, east.id, "Start"), 24.0);
    assert_eq!(x(&app, east.id, "End"), 24.0);
    // The walls joined at its corners stretch to meet it.
    let stretched = walls
        .iter()
        .filter(|&&id| id != east.id)
        .filter(|&&id| x(&app, id, "Start") == 24.0 || x(&app, id, "End") == 24.0)
        .count();
    assert_eq!(stretched, 2);
    assert_eq!(app.history.undo_label(), Some("Move Room Wall"));
    app.undo();
    assert_eq!(x(&app, east.id, "Start"), 20.0, "one step undoes the drag");
}

#[test]
fn a_door_is_cut_selected_and_the_plan_stays_edited() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let door = app.selected.unwrap();
    let instance = app.world.get(door).unwrap();
    assert_eq!(instance.class(), ClassName::PlanOpening);
    assert_eq!(instance.name(), "Door");
    assert_eq!(instance.property("Sill"), Some(&Value::Number(0.0)));
    assert_eq!(
        instance.property("Wall"),
        Some(&Value::Instance(Some(walls[0])))
    );
    // Its frame (two sides and a head, and in an outside wall the same
    // again round its transom) and the first preset's panelled leaf: two
    // stiles, three rails and a stile between its panels.
    let named = |name: &str| {
        instance
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == name)
            .count()
    };
    assert_eq!((named("Frame"), named("Leaf")), (6, 7));
    assert_eq!(app.floor_plan_editing(), Some(plan));
    // A part a wall made edits the plan too.
    let part = app.world.get(walls[1]).unwrap().children()[0];
    app.select_from_viewport(Some(part));
    assert_eq!(app.floor_plan_editing(), Some(plan));
}

#[test]
fn baking_any_wall_bakes_the_whole_plan_into_one_model() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    let made: usize = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().children().len())
        .sum();
    app.apply(walls[2], Edit::BakeSpline);
    assert!(app.world.get(plan).is_none());
    let model = app.selected.unwrap();
    let baked = app.world.get(model).unwrap();
    assert_eq!(baked.class(), ClassName::Model);
    assert_eq!(baked.name(), "Floor Plan");
    assert_eq!(baked.children().len(), made);
    assert_eq!(app.history.undo_label(), Some("Bake Floor Plan"));
    app.undo();
    app.generate_frame();
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
}

#[test]
fn a_new_floor_plans_trims_are_white_painted_wood_added_to_the_project() {
    let folder = super::tests::copy_of_example("part", "painted-trim");
    let mut app = EditorApp::new(Some(&folder));
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let instance = app.world.get(plan).unwrap();
    assert_eq!(
        instance.property("TrimColor"),
        Some(&Value::Color3(super::floor_plans::NEW_TRIM_COLOR))
    );
    let Some(Value::String(file)) = instance.property("TrimMaterialVariant").cloned() else {
        panic!("a trim material");
    };
    assert!(file.ends_with("Painted wood.material.json"), "{file}");
    assert!(folder.join(&file).is_file(), "{file}");
    // A door's casing, outside, is drawn from it.
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    app.generate_frame();
    let door = app.selected.unwrap();
    let drawn_from_it = app.world.descendants(door).into_iter().any(|id| {
        app.world
            .get(id)
            .and_then(|part| part.property("MaterialVariant"))
            == Some(&Value::String(file.clone()))
    });
    assert!(drawn_from_it);
}

#[test]
fn with_no_project_a_new_floor_plan_keeps_the_classs_trim() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    assert_eq!(
        app.world.get(plan).unwrap().property("TrimMaterialVariant"),
        Some(&Value::String(String::new()))
    );
}

#[test]
fn a_new_house_stands_on_its_foundation_and_its_outside_doors_have_a_stoop_and_a_lantern() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    assert_eq!(
        app.world.get(plan).unwrap().property("Foundation"),
        Some(&Value::Bool(true))
    );
    square(&mut app, plan);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    let walls = children_of(&app, plan, ClassName::PlanWall);
    let door_in = |app: &mut EditorApp, wall| {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset: 5.0,
        });
        app.selected.unwrap()
    };
    let outside = door_in(&mut app, walls[0]);
    let inside = door_in(&mut app, walls[4]);
    let lantern = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "PlanPorchLight".to_owned(),
        item: "Lantern".to_owned(),
    });
    let door = app.world.get(outside).unwrap();
    assert_eq!(door.property("Stoop"), Some(&Value::Bool(true)));
    assert_eq!(door.property("PorchLight"), Some(&lantern));
    // A door between rooms keeps the class's: no stoop, no light.
    let door = app.world.get(inside).unwrap();
    assert_eq!(door.property("Stoop"), Some(&Value::Bool(false)));
    assert_ne!(door.property("PorchLight"), Some(&lantern));
}

#[test]
fn a_new_front_door_has_a_transom_flat_casing_and_a_cap_and_keeps_them_as_a_panel_door() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    let walls = children_of(&app, plan, ClassName::PlanWall);
    let door_in = |app: &mut EditorApp, wall| {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset: 5.0,
        });
        app.history.seal();
        app.selected.unwrap()
    };
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    let number = |app: &EditorApp, id, name| match app.world.get(id).unwrap().property(name) {
        Some(Value::Number(n)) => *n,
        other => panic!("{other:?}"),
    };
    let outside = door_in(&mut app, walls[0]);
    let door = app.world.get(outside).unwrap();
    assert_eq!(door.property("Casing"), Some(&item("PlanCasing", "Flat")));
    assert_eq!(
        door.property("HeadStyle"),
        Some(&item("PlanOpeningHead", "Cap"))
    );
    assert_eq!(number(&app, outside, "Transom"), 5.0);
    // The Panel Door's 6, and the transom's 0.75 over it.
    assert!((number(&app, outside, "Height") - 6.75).abs() < 1e-6);
    // A door between rooms is plain.
    let inside = door_in(&mut app, walls[4]);
    assert_eq!(number(&app, inside, "Transom"), 0.0);
    assert!((number(&app, inside, "Height") - 6.0).abs() < 1e-6);
    // Its preset is still lit, and set again it keeps the transom, as a
    // pair of doors does; a garage door loses it.
    let read = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let front: Vec<_> = read(&app).into_iter().filter(|o| o.id == outside).collect();
    let panel = &PRESETS[preset_index("Panel Door")];
    assert!(panel.matches(&front[0]));
    app.change_openings(&front, OpeningChange::Preset(preset_index("Panel Door")));
    app.history.seal();
    assert!((number(&app, outside, "Height") - 6.75).abs() < 1e-6);
    let front: Vec<_> = read(&app).into_iter().filter(|o| o.id == outside).collect();
    app.change_openings(&front, OpeningChange::Preset(preset_index("Double Doors")));
    app.history.seal();
    assert!((number(&app, outside, "Height") - 6.75).abs() < 1e-6);
    let front: Vec<_> = read(&app).into_iter().filter(|o| o.id == outside).collect();
    app.change_openings(&front, OpeningChange::Preset(preset_index("Garage Door")));
    app.history.seal();
    assert_eq!(number(&app, outside, "Transom"), 0.0);
    assert!((number(&app, outside, "Height") - 6.1).abs() < 1e-6);
    // Under walls too low for a transom and its cap, a door has none.
    app.set_storey_height(plan, 7.0);
    app.history.seal();
    let low = door_in(&mut app, walls[1]);
    assert_eq!(number(&app, low, "Transom"), 0.0);
}

#[test]
fn baking_a_weathered_house_saves_its_wear_stains_pictures_in_the_project() {
    let folder = super::tests::copy_of_example("part", "wear-bake");
    let mut app = EditorApp::new(Some(&folder));
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let weathering = app.world.create(ClassName::Weathering).unwrap();
    app.world.set_parent(weathering, Some(plan)).unwrap();
    for (name, value) in [
        ("Age", Value::Number(1.0)),
        ("FollowsClimate", Value::Bool(false)),
    ] {
        app.world.set_property(weathering, name, value).unwrap();
    }
    app.generate_frame();
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.apply(walls[0], Edit::BakeSpline);
    let model = app.selected.unwrap();
    let textures: Vec<String> = app
        .world
        .descendants(model)
        .into_iter()
        .filter_map(|id| app.world.get(id))
        .filter(|decal| decal.class() == ClassName::ProjectedDecal && decal.name() == "Wear")
        .filter_map(|decal| match decal.property("Texture") {
            Some(Value::String(texture)) => Some(texture.clone()),
            _ => None,
        })
        .collect();
    // The walls' feet at least are splashed; every stain now draws from a
    // picture saved in the project, not one made in memory.
    assert!(!textures.is_empty());
    for texture in &textures {
        assert!(texture.starts_with("assets/decals/wear/"), "{texture}");
        assert!(folder.join(texture).is_file(), "{texture}");
    }
}

fn preset_index(name: &str) -> usize {
    PRESETS.iter().position(|p| p.name == name).unwrap()
}

#[test]
fn the_door_tool_makes_the_preset_picked_in_the_panel() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.viewport
        .plan
        .pick_preset(OpeningKind::Door, preset_index("Double Doors"));
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let door = app.selected.unwrap();
    let instance = app.world.get(door).unwrap();
    assert_eq!(instance.property("Leaves"), Some(&Value::Number(2.0)));
    assert_eq!(instance.property("Width"), Some(&Value::Number(5.6)));
    // A window tool keeps its own preset.
    assert_eq!(
        app.viewport.plan.preset(OpeningKind::Window).name,
        "Double Hung"
    );
}

#[test]
fn a_preset_or_a_flip_changes_the_selected_openings_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for wall in [walls[0], walls[2]] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset: 10.0,
        });
        app.history.seal();
    }
    let doors = children_of(&app, plan, ClassName::PlanOpening);
    let read = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    app.change_openings(
        &read(&app),
        OpeningChange::Preset(preset_index("French Doors")),
    );
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Make 2 Openings French Doors")
    );
    assert!(read(&app).iter().all(|o| o.glazed && o.leaves == 2));
    let glass = |app: &EditorApp| {
        app.world
            .get(doors[0])
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == "Glass")
            .count()
    };
    // Two leaves, four panes up each, and (in an outside wall) the five
    // lights of its transom.
    assert_eq!(glass(&app), 13);

    let first = read(&app)[0].clone();
    app.change_openings(&[first], OpeningChange::Flip);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Flip Door"));
    assert!(read(&app)[0].flip && !read(&app)[1].flip);

    app.undo();
    app.undo();
    assert!(
        read(&app)
            .iter()
            .all(|o| !o.glazed && o.leaves == 1 && !o.flip)
    );
    // Only the transom's lights.
    assert_eq!(glass(&app), 5);
}

#[test]
fn stairs_are_drawn_as_the_stairs_tool_says_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.viewport.plan.stair_shape = axcenity_procedural::floor_plan::StairShape::U;
    app.viewport.plan.stair_turn_left = false;
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(2.0, 2.0),
        end: Vec2::new(2.0, 10.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Stairs"));
    let stairs = app.selected.unwrap();
    let instance = app.world.get(stairs).unwrap();
    assert_eq!(instance.class(), ClassName::PlanStair);
    let item = |value: &Value| match value {
        Value::EnumItem(item) => item.item.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(item(instance.property("Shape").unwrap()), "U");
    assert_eq!(item(instance.property("Turn").unwrap()), "Right");
    // With railings, as the panel has it by default.
    assert_eq!(item(instance.property("Railing").unwrap()), "Both");
    // Its steps, a landing, and a floor plan still edited.
    assert!(instance.children().len() > 10);
    assert_eq!(app.floor_plan_editing(), Some(plan));
    app.undo();
    assert!(app.world.get(stairs).unwrap().parent().is_none());
}

#[test]
fn a_level_above_copies_the_walls_rooms_and_windows_and_bakes_with_the_house() {
    // In a project: its swept pieces' models are saved as it bakes.
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-floor-plan-level-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Level Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall: walls[0],
            kind,
            offset: if kind == OpeningKind::Door { 5.0 } else { 15.0 },
        });
    }
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(4.0, 4.0),
        end: Vec2::new(4.0, 16.0),
    });
    app.history.seal();
    app.add_level_above(plan);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Level 2"));
    let level = children_of(&app, plan, ClassName::FloorPlan)[0];
    assert_eq!(app.selected, Some(level));
    assert_eq!(app.floor_plan_editing(), Some(level));
    let instance = app.world.get(level).unwrap();
    assert_eq!(instance.name(), "Level 2");
    let origin = |id: InstanceId| match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(v)) => *v,
        other => panic!("{other:?}"),
    };
    // On top of a new plan's walls (7.75) and 1 of floor.
    let up = super::floor_plans::NEW_WALL_HEIGHT as f32 + 1.0;
    assert!((origin(level).y - origin(plan).y - up).abs() < 1e-3);
    assert_eq!(children_of(&app, level, ClassName::PlanWall).len(), 4);
    assert_eq!(children_of(&app, level, ClassName::PlanRoom).len(), 1);
    let openings = children_of(&app, level, ClassName::PlanOpening);
    assert_eq!(openings.len(), 1, "only the window");
    let upper_walls = children_of(&app, level, ClassName::PlanWall);
    assert_eq!(
        app.world.get(openings[0]).unwrap().property("Wall"),
        Some(&Value::Instance(Some(upper_walls[0])))
    );
    // Its floor leaves a stairwell: wedges, not one box.
    let room = children_of(&app, level, ClassName::PlanRoom)[0];
    assert!(app.world.get(room).unwrap().children().len() > 2);

    // Baking from upstairs bakes the whole house, the level inside it.
    app.apply(upper_walls[1], Edit::BakeSpline);
    let model = app.selected.unwrap();
    assert_eq!(app.world.get(model).unwrap().name(), "Floor Plan");
    let inner = app
        .world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::Model)
        .unwrap();
    assert_eq!(app.world.get(inner).unwrap().name(), "Level 2");
    assert!(app.world.get(plan).is_none());
    app.undo();
    assert!(app.world.get(plan).is_some());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_roof_is_added_over_the_walls_and_its_shape_changed_in_one_step() {
    use axcenity_procedural::floor_plan::RoofShape;
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.add_plan_roof(plan);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Roof"));
    let roof = app.selected.unwrap();
    assert_eq!(app.world.get(roof).unwrap().class(), ClassName::PlanRoof);
    assert_eq!(app.floor_plan_editing(), Some(plan));
    let shape = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().roofs[0].shape;
    assert_eq!(shape(&app), RoofShape::Gable);
    let pieces = |app: &EditorApp, name: &str| {
        app.world
            .get(roof)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == name)
            .count()
    };
    assert!(pieces(&app, "Roof") > 0 && pieces(&app, "Gable") > 0);

    app.change_roof_shape(roof, RoofShape::Hip);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Make Roof Hip"));
    assert_eq!(shape(&app), RoofShape::Hip);
    app.generate_frame();
    assert_eq!(pieces(&app, "Gable"), 0);
    // A mansard takes a nearly flat top in the same step, and gives a new
    // roof's pitch (9 in 12) back after.
    let pitch = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().roofs[0].pitch;
    let new = (super::roof_coverings::NEW_ROOF_PITCH as f32).to_radians();
    assert!((pitch(&app) - new).abs() < 1e-6);
    app.change_roof_shape(roof, RoofShape::Mansard);
    app.history.seal();
    assert_eq!(pitch(&app), 15f32.to_radians());
    app.change_roof_shape(roof, RoofShape::Gambrel);
    app.history.seal();
    assert!((pitch(&app) - new).abs() < 1e-6);
    app.undo();
    app.undo();
    assert_eq!(shape(&app), RoofShape::Hip);
    assert!((pitch(&app) - new).abs() < 1e-6);
    app.undo();
    assert_eq!(shape(&app), RoofShape::Gable);
    app.undo();
    assert!(app.world.get(roof).unwrap().parent().is_none());
}

#[test]
fn a_rooms_paint_and_trims_are_switched_on_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    let rooms = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().rooms;
    app.switch_rooms(&rooms(&app), "Baseboard", true);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Baseboards of Room"));
    app.switch_rooms(&rooms(&app), "PaintWalls", true);
    app.history.seal();
    app.generate_frame();
    let count = |app: &EditorApp, name: &str| {
        app.world
            .get(room)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == name)
            .count()
    };
    // One baseboard moulding round the room.
    assert_eq!(count(&app, "Baseboard"), 1);
    // The paint is drawn on the walls themselves, as their lowest layer.
    let wall = children_of(&app, plan, ClassName::PlanWall)[0];
    let fills = |app: &EditorApp| axcenity_procedural::paint_frame::room_fills(&app.world, wall);
    assert_eq!(fills(&app).len(), 1);
    assert!(rooms(&app)[0].paint.is_some());
    app.undo();
    app.generate_frame();
    assert!(fills(&app).is_empty());
    assert!(rooms(&app)[0].baseboard);
}

#[test]
fn baking_saves_the_models_trim_sheet_trims_are_drawn_with() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-floor-plan-trims-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Trim Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let textures = folder.join("textures/Oak");
    std::fs::create_dir_all(&textures).unwrap();
    std::fs::write(
        textures.join("Oak.trim.json"),
        r#"{"format": 1, "width": 64, "height": 64, "units_across": 8,
            "strips": [{"name": "Casing", "role": "casing", "v0": 0, "v1": 16, "height_units": 0.3}]}"#,
    )
    .unwrap();
    app.assets.put_texture(
        "textures/Oak/Oak.png",
        axcenity_assets::Image::new(2, 2, vec![200; 16]),
    );
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.world
        .set_property(
            plan,
            "TrimSheet",
            Value::String("textures/Oak/Oak.trim.json".to_owned()),
        )
        .unwrap();
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    // Without the lantern an outside door now comes with (its pieces are
    // models of their own).
    let door = app.selected.unwrap();
    app.world
        .set_property(
            door,
            "PorchLight",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanPorchLight".to_owned(),
                item: "None".to_owned(),
            }),
        )
        .unwrap();
    app.generate_frame();
    app.bake_floor_plan(plan);
    let model = app.selected.unwrap();
    let meshes: Vec<String> = app
        .world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| match app.world.get(id)?.property("MeshId") {
            Some(Value::String(mesh)) => Some(mesh.clone()),
            _ => None,
        })
        .collect();
    // The door's frame, drawn with the sheet, its casing swept on each
    // face, and (an outside door) its deadbolt's rose on each face, its
    // transom's frame and its cap.
    assert_eq!(meshes.len(), 11, "{meshes:?}");
    for (i, mesh) in meshes.iter().enumerate() {
        assert!(mesh.ends_with(&format!("#Piece{}", i + 1)), "{mesh}");
        let file = mesh.split('#').next().unwrap();
        assert!(folder.join(file).exists(), "{file}");
    }
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_material_dropped_on_a_floor_or_wall_goes_to_the_plan_and_stays_after_remaking() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.history.seal();
    square(&mut app, plan);
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    let wall = children_of(&app, plan, ClassName::PlanWall)[0];
    let floor = app.world.get(room).unwrap().children()[0];
    let piece = app.world.get(wall).unwrap().children()[0];
    let oak = "assets/materials/Oak.material.json";
    let brick = "assets/materials/Brick.material.json";
    app.use_material(oak, "Oak", vec![floor]);
    assert_eq!(app.history.undo_label(), Some("Material Oak"));
    app.use_material(brick, "Brick", vec![piece]);
    let text = |app: &EditorApp, id: InstanceId, name: &str| {
        app.world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    assert_eq!(text(&app, room, "FloorMaterialVariant"), oak);
    assert_eq!(text(&app, plan, "WallMaterialVariant"), brick);
    // The parts the plan makes again draw them.
    app.generate_frame();
    let floor = app.world.get(room).unwrap().children()[0];
    assert_eq!(text(&app, floor, "MaterialVariant"), oak);
    let piece = app.world.get(wall).unwrap().children()[0];
    assert_eq!(text(&app, piece, "MaterialVariant"), brick);
    app.undo();
    assert_eq!(text(&app, plan, "WallMaterialVariant"), "");
}

#[test]
fn a_room_gets_a_roof_of_its_own_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.history.seal();
    square(&mut app, plan);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    assert_eq!(rooms.len(), 2);
    let read = Plan::of(&app.world, plan).unwrap();
    let wing = read
        .rooms
        .iter()
        .find(|r| r.id == rooms[1])
        .unwrap()
        .clone();
    app.give_rooms_a_roof(plan, &[wing]);
    app.history.seal();
    let roofs = children_of(&app, plan, ClassName::PlanRoof);
    assert_eq!(roofs.len(), 1);
    assert_eq!(
        app.world.get(rooms[1]).unwrap().property("Roof"),
        Some(&Value::Instance(Some(roofs[0])))
    );
    assert_eq!(app.selected, Some(roofs[0]));
    assert!(
        app.history
            .undo_label()
            .unwrap()
            .starts_with("Add Roof Over")
    );
    // It made a roof over that room alone.
    assert!(!app.world.get(roofs[0]).unwrap().children().is_empty());
    app.undo();
    assert!(children_of(&app, plan, ClassName::PlanRoof).is_empty());
    assert_eq!(
        app.world.get(rooms[1]).unwrap().property("Roof"),
        Some(&Value::Instance(None))
    );
}

#[test]
fn flights_drawn_on_from_each_other_get_a_landing_and_their_points_and_height_move_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    for (start, end) in [((0.0, 0.0), (0.0, 8.0)), ((0.0, 8.0), (8.0, 8.0))] {
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(start.0, start.1),
            end: Vec2::new(end.0, end.1),
        });
        app.history.seal();
    }
    let flights = children_of(&app, plan, ClassName::PlanStair);
    let landings = |app: &EditorApp| {
        app.world
            .get(flights[0])
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == "Landing")
            .count()
    };
    assert!(landings(&app) > 0);
    // Where they meet moves for both, one step.
    for x in [1.0, 2.0] {
        app.plan_action(PlanAction::SetStairPoints(vec![
            ((flights[0], false), Vec2::new(x, 8.0)),
            ((flights[1], true), Vec2::new(x, 8.0)),
        ]));
    }
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Stairs Point"));
    let at = Some(Value::Vector2(axcenity_core::Vector2::new(2.0, 8.0)));
    assert_eq!(end(&app, flights[0], "End"), at);
    assert_eq!(end(&app, flights[1], "Start"), at);
    assert!(landings(&app) > 0);
    // The first flight's top, dragged down: its own Rise.
    app.plan_action(PlanAction::SetStairRise {
        stair: flights[0],
        rise: 4.0,
    });
    app.history.seal();
    assert_eq!(end(&app, flights[0], "Rise"), Some(Value::Number(4.0)));
    let read = Plan::of(&app.world, plan).unwrap();
    assert!((read.stairs[1].flight.base - 4.0).abs() < 1e-3);
    app.undo();
    assert_eq!(end(&app, flights[0], "Rise"), Some(Value::Number(0.0)));
}

#[test]
fn the_railing_tool_clicks_posts_in_place_and_railings_move_by_their_points() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    for (start, end) in [((0.0, 0.0), (6.0, 0.0)), ((6.0, 0.0), (6.0, 4.0))] {
        app.plan_action(PlanAction::AddRailing {
            plan,
            start: Vec2::new(start.0, start.1),
            end: Vec2::new(end.0, end.1),
        });
        app.history.seal();
    }
    assert_eq!(app.history.undo_label(), Some("Add Railing2"));
    let railings = children_of(&app, plan, ClassName::PlanRailing);
    assert_eq!(railings.len(), 2);
    let parts = |app: &EditorApp, id: InstanceId| app.world.get(id).unwrap().children().len();
    assert!(parts(&app, railings[0]) > 5);
    // The corner moves for both.
    app.plan_action(PlanAction::SetStairPoints(vec![
        ((railings[0], false), Vec2::new(8.0, 0.0)),
        ((railings[1], true), Vec2::new(8.0, 0.0)),
    ]));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Railing Point"));
    let at = Some(Value::Vector2(axcenity_core::Vector2::new(8.0, 0.0)));
    assert_eq!(end(&app, railings[1], "Start"), at);
    app.undo();
    app.undo();
    assert!(app.world.get(railings[1]).unwrap().parent().is_none());
}

#[test]
fn the_ribbons_architecture_tools_insert_a_plan_when_none_is_edited() {
    use super::command_palette::Command;
    let mut app = EditorApp::new(None);
    let ctx = crate::theme::test_context();
    assert_eq!(app.floor_plan_editing(), None);
    // Stairs with nothing selected: a new plan, edited with Stairs.
    app.run_command(&ctx, Command::PlanTool(PlanTool::Stairs));
    let plan = app.floor_plan_editing().expect("a plan was inserted");
    assert_eq!(app.world.get(plan).unwrap().class(), ClassName::FloorPlan);
    assert_eq!(app.viewport.plan.tool, PlanTool::Stairs);
    // Another tool keeps that plan.
    app.run_command(&ctx, Command::PlanTool(PlanTool::Railing));
    assert_eq!(app.floor_plan_editing(), Some(plan));
    assert_eq!(app.viewport.plan.tool, PlanTool::Railing);
    // Roof adds one over it.
    app.run_command(&ctx, Command::AddPlanRoof);
    assert_eq!(children_of(&app, plan, ClassName::PlanRoof).len(), 1);
    // Every one of them is in the palette, under the ribbon's group.
    let commands = app.palette_commands(&ctx);
    for name in ["Wall", "Room", "Door", "Stairs", "Railing", "Roof"] {
        assert!(
            commands
                .iter()
                .any(|c| c.entry.title == name && c.entry.detail.contains("Architecture")),
            "{name}"
        );
    }
}

#[test]
fn the_floor_plan_panel_docks_as_a_tab_and_leaves_the_view() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let ctx = theme::test_context();
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    let panel = super::tool_panel::menu_id(Pane::FloorPlan);
    let shown = |app: &mut EditorApp| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let ctx = ui.ctx();
            app.floor_plan_panel(ctx, viewport);
        });
        out.textures_delta.clear();
        ctx.memory(|memory| memory.area_rect(panel)).is_some()
    };
    assert!(shown(&mut app), "over the view while the plan is edited");
    assert!(!app.layout.is_open(Pane::FloorPlan));
    app.layout.open(Pane::FloorPlan);
    let ctx2 = theme::test_context();
    let mut out = ctx2.run_ui(egui::RawInput::default(), |ui| {
        let ctx = ui.ctx();
        app.floor_plan_panel(ctx, viewport);
    });
    out.textures_delta.clear();
    assert!(
        ctx2.memory(|memory| memory.area_rect(panel)).is_none(),
        "docked, it isn't over the view"
    );
    // The tab draws the same tools for the plan.
    let mut out = ctx2.run_ui(egui::RawInput::default(), |ui| {
        let ctx = ui.ctx();
        let _ = ctx;
        app.floor_plan_pane(ui);
    });
    out.textures_delta.clear();
    assert_eq!(app.floor_plan_editing(), Some(plan));
}

#[test]
fn number_keys_type_a_length_while_walls_are_drawn_instead_of_picking_a_tool() {
    let mut app = EditorApp::new(None);
    let ctx = crate::theme::test_context();
    app.run_command(
        &ctx,
        super::command_palette::Command::PlanTool(PlanTool::Wall),
    );
    let plan = app.floor_plan_editing().expect("a plan was inserted");
    let before = app.tool;
    app.viewport.plan.start_run(plan, Vec2::ZERO);
    super::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Num2);
    assert_eq!(app.tool, before, "2 is the length's, not the Move tool's");
    // Once the run ends, 2 is Move again.
    app.viewport.plan.stop();
    super::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Num2);
    assert_eq!(app.tool, crate::gizmo::Tool::Move);
}

#[test]
fn a_style_dresses_every_level_roof_window_and_room_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall: walls[0],
            kind,
            offset: if kind == OpeningKind::Door { 5.0 } else { 15.0 },
        });
    }
    app.history.seal();
    app.add_level_above(plan);
    app.history.seal();
    let level = children_of(&app, plan, ClassName::FloorPlan)[0];
    app.add_plan_roof(level);
    app.history.seal();
    let roof = children_of(&app, level, ClassName::PlanRoof)[0];
    let door = children_of(&app, plan, ClassName::PlanOpening)
        .into_iter()
        .find(|&id| {
            matches!(app.world.get(id).unwrap().property("Kind"),
                Some(Value::EnumItem(item)) if item.item == "Door")
        })
        .unwrap();
    let upper_window = children_of(&app, level, ClassName::PlanOpening)[0];
    let props = |app: &EditorApp, id: InstanceId| -> Vec<(&'static str, Value)> {
        app.world
            .get(id)
            .unwrap()
            .properties()
            .map(|(name, value)| (name, value.clone()))
            .collect()
    };
    let door_before = props(&app, door);
    let item = |app: &EditorApp, id: InstanceId, name: &str| match app
        .world
        .get(id)
        .unwrap()
        .property(name)
    {
        Some(Value::EnumItem(item)) => item.item.clone(),
        other => panic!("{other:?}"),
    };
    let on = |app: &EditorApp, id: InstanceId, name: &str| {
        app.world.get(id).unwrap().property(name).cloned()
    };

    // Applied from the level above, it dresses the whole house.
    let style = STYLES.iter().find(|s| s.name == "Stone Lodge").unwrap();
    app.apply_plan_style(level, style);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Style Floor Plan Stone Lodge")
    );
    for id in [plan, level] {
        assert_eq!(on(&app, id, "Cladding"), Some(Value::Bool(true)));
        assert_eq!(
            on(&app, id, "CladdingMaterial"),
            Some(Value::Material(axcenity_core::Material::Slate))
        );
    }
    assert_eq!(item(&app, roof, "Shape"), "Hip");
    assert_eq!(item(&app, roof, "Eaves"), "Open");
    assert_eq!(item(&app, upper_window, "WindowType"), "Casement");
    for room in [plan, level].map(|p| children_of(&app, p, ClassName::PlanRoom)[0]) {
        assert_eq!(on(&app, room, "Baseboard"), Some(Value::Bool(true)));
    }
    // A door takes only its leaves' look; its size, swing and frame stay
    // its own, as a door's frame isn't a window's.
    let changed: Vec<&str> = props(&app, door)
        .into_iter()
        .zip(&door_before)
        .filter(|(now, before)| now != *before)
        .map(|((name, _), _)| name)
        .collect();
    assert!(changed.contains(&"LeafMaterialVariant"), "{changed:?}");
    assert!(
        changed
            .iter()
            .all(|name| matches!(*name, "LeafMaterialVariant" | "LeafColor")),
        "{changed:?}"
    );

    // One undo puts it all back.
    app.undo();
    for id in [plan, level] {
        assert_eq!(on(&app, id, "Cladding"), Some(Value::Bool(false)));
    }
    // As the Window tool placed it: its first preset, Double Hung.
    assert_eq!(item(&app, upper_window, "WindowType"), "DoubleHung");
    assert_ne!(item(&app, roof, "Shape"), "Hip");
}

#[test]
fn columns_and_beams_are_added_and_moved_on_the_plan_one_step_each() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddColumn {
        plan,
        at: Vec2::new(2.0, 3.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Column"));
    let column = children_of(&app, plan, ClassName::PlanColumn)[0];
    assert_eq!(app.selected, Some(column));
    // Its parts are made: a round column, one turned piece.
    assert_eq!(app.world.get(column).unwrap().children().len(), 1);
    app.plan_action(PlanAction::AddBeam {
        plan,
        start: Vec2::new(2.0, 3.0),
        end: Vec2::new(12.0, 3.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Beam"));
    let beam = children_of(&app, plan, ClassName::PlanBeam)[0];
    assert_eq!(app.world.get(beam).unwrap().children().len(), 1);
    // Dragging the column's point and the beam's end with it.
    app.plan_action(PlanAction::SetStairPoints(vec![
        ((column, true), Vec2::new(3.0, 3.0)),
        ((beam, true), Vec2::new(3.0, 3.0)),
    ]));
    app.history.seal();
    let point = |id: InstanceId, name: &str| app.world.get(id).unwrap().property(name).cloned();
    assert_eq!(
        point(column, "Point"),
        Some(Value::Vector2(axcenity_core::Vector2::new(3.0, 3.0)))
    );
    assert_eq!(
        point(beam, "Start"),
        Some(Value::Vector2(axcenity_core::Vector2::new(3.0, 3.0)))
    );
    assert_eq!(point(column, "Start"), None);
}

#[test]
fn a_skylight_click_puts_one_in_the_roof_slope_over_it() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.add_plan_roof(plan);
    app.history.seal();
    // Hip, so every side slopes.
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    app.change_roof_shape(roof, axcenity_procedural::floor_plan::RoofShape::Hip);
    app.history.seal();
    app.plan_action(PlanAction::AddSkylight {
        plan,
        at: Vec2::new(10.0, 4.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Skylight"));
    let light = children_of(&app, plan, ClassName::PlanSkylight)[0];
    assert_eq!(app.selected, Some(light));
    // A curb of four sides, its glass and the eight flashing sheets
    // round it.
    assert_eq!(app.world.get(light).unwrap().children().len(), 13);
    app.plan_action(PlanAction::SetStairPoints(vec![(
        (light, true),
        Vec2::new(10.0, 16.0),
    )]));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Skylight"));
    assert_eq!(
        app.world.get(light).unwrap().property("Point"),
        Some(&Value::Vector2(axcenity_core::Vector2::new(10.0, 16.0)))
    );
    assert_eq!(app.world.get(light).unwrap().children().len(), 13);
}

#[test]
fn a_chimney_click_stands_one_through_the_roof_or_against_a_wall() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.add_plan_roof(plan);
    app.history.seal();
    let names = |app: &EditorApp, id| -> Vec<String> {
        app.world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .map(|c| app.world.get(*c).unwrap().name().to_owned())
            .collect()
    };
    // Inside the walls: up through the roof, no base or shoulders.
    app.plan_action(PlanAction::AddChimney {
        plan,
        at: Vec2::new(10.0, 8.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Chimney"));
    let chimney = children_of(&app, plan, ClassName::PlanChimney)[0];
    assert_eq!(app.selected, Some(chimney));
    let inside = names(&app, chimney);
    assert!(inside.iter().any(|n| n == "ChimneyStack"), "{inside:?}");
    // A new one is a plain colonial stack, about 1.0 by 0.8 m: its crown
    // and flue, no corbels flaring under the crown and no pots.
    assert!(inside.iter().any(|n| n == "ChimneyFlue"), "{inside:?}");
    assert!(
        !inside
            .iter()
            .any(|n| n == "ChimneyPot" || n == "ChimneyCorbel"),
        "{inside:?}"
    );
    let size = |name| app.world.get(chimney).unwrap().property(name).cloned();
    assert_eq!(size("Width"), Some(Value::Number(2.85)));
    assert_eq!(size("Depth"), Some(Value::Number(2.3)));
    assert!(!inside.iter().any(|n| n == "ChimneyBase"), "{inside:?}");
    // Dragged outside a wall: it stands against it from the ground.
    app.plan_action(PlanAction::SetStairPoints(vec![(
        (chimney, true),
        Vec2::new(-2.0, 8.0),
    )]));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Chimney"));
    let outside = names(&app, chimney);
    assert!(outside.iter().any(|n| n == "ChimneyBase"), "{outside:?}");
    assert!(
        outside.iter().any(|n| n == "ChimneyShoulder"),
        "{outside:?}"
    );
}

#[test]
fn stairs_ramps_columns_and_railings_outside_the_walls_stand_on_the_ground_under_them() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    // The ground: a broad slab whose top is 2.5 under the plan's floor
    // outside the house, and a step up to 1 under it past x = 40.
    let floor = Plan::of(&app.world, plan).unwrap().settings.origin.y;
    let workspace = app.world.workspace();
    for (x, top, width) in [(0.0, floor - 2.5, 80.0), (50.0, floor - 1.0, 20.0)] {
        let slab = app.world.create(ClassName::Part).unwrap();
        app.world.set_parent(slab, Some(workspace)).unwrap();
        let set = |app: &mut EditorApp, name: &str, value: Value| {
            app.world.set_property(slab, name, value).unwrap();
        };
        set(&mut app, "Anchored", Value::Bool(true));
        set(
            &mut app,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(width, 1.0, 80.0)),
        );
        set(
            &mut app,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(x, top - 0.5, 10.0)),
        );
    }
    let number = |app: &EditorApp, id: InstanceId, name: &str| match app
        .world
        .get(id)
        .unwrap()
        .property(name)
    {
        Some(Value::Number(n)) => *n as f32,
        other => panic!("{name} is {other:?}"),
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;

    // Outside the walls: on the slab.
    app.plan_action(PlanAction::AddRamp {
        plan,
        start: Vec2::new(25.0, 5.0),
        end: Vec2::new(25.0, 35.0),
    });
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(-5.0, 5.0),
        end: Vec2::new(-5.0, 15.0),
    });
    app.plan_action(PlanAction::AddColumn {
        plan,
        at: Vec2::new(30.0, 30.0),
    });
    // From the low ground up onto the step.
    app.plan_action(PlanAction::AddRailing {
        plan,
        start: Vec2::new(30.0, -5.0),
        end: Vec2::new(45.0, -5.0),
    });
    let one = |class| children_of(&app, plan, class)[0];
    let (ramp, stair, column, railing) = (
        one(ClassName::PlanRamp),
        one(ClassName::PlanStair),
        one(ClassName::PlanColumn),
        one(ClassName::PlanRailing),
    );
    for id in [ramp, stair, column, railing] {
        assert!(near(number(&app, id, "Base"), -2.5), "{id:?}");
    }
    assert!(near(number(&app, railing, "Rise"), 1.5));
    // The ramp's solid reaches down to the slab, not hanging at the floor.
    let lowest = app
        .world
        .get(ramp)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&piece| {
            let piece = app.world.get(piece)?;
            let at = piece.property("Position")?.as_vector3()?;
            let size = piece.property("Size")?.as_vector3()?;
            Some(at.y - size.y / 2.0)
        })
        .fold(f32::MAX, f32::min);
    assert!(near(lowest, floor - 2.5), "{lowest}");

    // Drawn on round a turn, a ramp carries on from the first's top as
    // wide as it, in its railing style, and climbs only what's left to
    // the floor.
    app.world
        .set_property(ramp, "Width", Value::Number(5.0))
        .unwrap();
    let glass = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "PlanRailingStyle".into(),
        item: "Glass".into(),
    });
    app.world
        .set_property(ramp, "RailingStyle", glass.clone())
        .unwrap();
    app.plan_action(PlanAction::AddRamp {
        plan,
        start: Vec2::new(25.0, 35.0),
        end: Vec2::new(55.0, 35.0),
    });
    let on = children_of(&app, plan, ClassName::PlanRamp)[1];
    assert!(near(number(&app, on, "Width"), 5.0));
    assert_eq!(
        app.world.get(on).unwrap().property("RailingStyle"),
        Some(&glass)
    );
    let drawn = Plan::of(&app.world, plan).unwrap();
    let pieces = axcenity_procedural::floor_plan::ramp_pieces(&drawn.ramps);
    assert_eq!(pieces[1].before, Some(0));
    assert!(near(pieces[1].top(), 0.0), "{:?}", pieces[1]);
    // Backspace's step takes it away again.
    app.plan_action(PlanAction::RemoveRamp(on));
    assert_eq!(children_of(&app, plan, ClassName::PlanRamp).len(), 1);

    // Inside the walls a new column stands on the floor.
    app.plan_action(PlanAction::AddColumn {
        plan,
        at: Vec2::new(10.0, 10.0),
    });
    let inside = children_of(&app, plan, ClassName::PlanColumn)[1];
    assert!(near(number(&app, inside, "Base"), 0.0));
}

#[test]
fn a_porch_drag_along_a_wall_adds_one_and_its_ends_move_with_the_select_tool() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.add_plan_roof(plan);
    app.history.seal();
    // The formal porch (the tool draws a patio first).
    app.viewport.plan.porch_kind = 3;
    app.plan_action(PlanAction::AddPorch {
        plan,
        start: Vec2::new(4.0, 0.0),
        end: Vec2::new(16.0, 0.0),
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Porch"));
    let porch = children_of(&app, plan, ClassName::PlanPorch)[0];
    assert_eq!(app.selected, Some(porch));
    let names = |app: &EditorApp| -> Vec<String> {
        app.world
            .get(porch)
            .unwrap()
            .children()
            .iter()
            .map(|&id| app.world.get(id).unwrap().name().to_owned())
            .collect()
    };
    let made = names(&app);
    // No Gutter: under Automatic a porch's eave this short drips off.
    for name in ["Deck", "Column", "Beam", "Roof"] {
        assert!(made.iter().any(|n| n == name), "{name}: {made:?}");
    }
    app.plan_action(PlanAction::SetStairPoints(vec![(
        (porch, false),
        Vec2::new(18.0, 0.0),
    )]));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Porch End"));
    assert_eq!(
        app.world.get(porch).unwrap().property("End"),
        Some(&Value::Vector2(axcenity_core::Vector2::new(18.0, 0.0)))
    );
    // Undo takes it away again, whole.
    app.undo();
    app.undo();
    assert!(children_of(&app, plan, ClassName::PlanPorch).is_empty());
}

#[test]
fn fewer_gutters_lays_out_every_older_roof_in_the_house_in_one_step() {
    use axcenity_core::EnumItem;
    let layout = |item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: "PlanRoofGutterLayout".to_owned(),
            item: item.to_owned(),
        })
    };
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = app.selected.unwrap();
    // A new roof is already Automatic: nothing to offer.
    assert!(app.roofs_with_every_gutter(plan).is_empty());
    // As a house saved before the setting loads: its roof and a level
    // above's.
    app.add_level_above(plan);
    app.history.seal();
    let level = children_of(&app, plan, ClassName::FloorPlan)[0];
    app.add_plan_roof(level);
    app.history.seal();
    let upper = app.selected.unwrap();
    for id in [roof, upper] {
        app.world
            .set_property(id, "GutterLayout", layout("AtEveryEnd"))
            .unwrap();
    }
    // Asked from either level, it's the whole house.
    assert_eq!(app.roofs_with_every_gutter(level).len(), 2);
    app.use_fewer_gutters(level);
    app.history.seal();
    let name = app.world.get(plan).unwrap().name().to_owned();
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Fewer Gutters on {name}").as_str())
    );
    for id in [roof, upper] {
        let got = app.world.get(id).unwrap().property("GutterLayout");
        assert_eq!(got, Some(&layout("Automatic")));
    }
    assert!(app.roofs_with_every_gutter(plan).is_empty());
    app.undo();
    assert_eq!(app.roofs_with_every_gutter(plan).len(), 2);
}

#[test]
fn gutters_by_hand_start_from_the_roofs_and_the_tools_hang_take_off_and_move_them() {
    use super::plan_gutters::GutterChoice;
    use axcenity_scene::Ray;
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 0.0),
            Vec2::new(30.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.history.seal();
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = app.selected.unwrap();
    // Straight down at `(x, y)` on the plan.
    let down = |app: &EditorApp, x: f32, y: f32| {
        let read = Plan::of(&app.world, plan).unwrap();
        Ray {
            origin: read.to_world(Vec2::new(x, y), 100.0),
            direction: axcenity_render::glam::Vec3::NEG_Y,
        }
    };
    let marks = |app: &EditorApp| {
        (
            children_of(app, plan, ClassName::PlanGutter).len(),
            children_of(app, plan, ClassName::PlanDownspout).len(),
        )
    };
    let made = |app: &EditorApp, name: &str| {
        app.world
            .get(roof)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == name)
            .count()
    };
    let layout = |app: &EditorApp| {
        let read = Plan::of(&app.world, plan).unwrap();
        (read.roofs[0].gutter_layout, read.roofs[0].gutters)
    };
    use axcenity_procedural::floor_plan::GutterLayout;

    // By Hand starts from what Automatic hangs: a gutter along each long
    // eave, a downspout at its far end; the roof makes the same.
    app.choose_gutters(plan, roof, GutterChoice::ByHand);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Gutters by Hand on Roof"));
    assert_eq!(layout(&app), (GutterLayout::ByHand, true));
    assert_eq!(marks(&app), (2, 2));
    assert_eq!(app.viewport.plan.tool, PlanTool::Gutter);
    app.generate_frame();
    assert_eq!(
        (made(&app, "Gutter"), made(&app, "Downspout") > 0),
        (2, true)
    );

    // The Gutter tool on the front eave takes its gutter and downspout
    // off, and again hangs one with a downspout at the end nearer.
    app.gutter_click(plan, down(&app, 3.0, -1.0));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Remove Gutter"));
    assert_eq!(marks(&app), (1, 1));
    app.generate_frame();
    assert_eq!(made(&app, "Gutter"), 1);
    app.gutter_click(plan, down(&app, 3.0, -1.0));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Gutter"));
    assert_eq!(marks(&app), (2, 2));
    // Nowhere near an eave: nothing.
    app.gutter_click(plan, down(&app, 15.0, 10.0));
    assert_eq!(app.history.undo_label(), Some("Add Gutter"));

    // The Downspout tool: a click on a gutter adds one, a click on it
    // takes it off, a drag moves one along.
    let middle = down(&app, 15.0, -1.0);
    app.downspout_click(plan, middle, middle);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Downspout"));
    assert_eq!(marks(&app), (2, 3));
    app.downspout_click(plan, middle, middle);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Remove Downspout"));
    assert_eq!(marks(&app), (2, 2));
    let spout = children_of(&app, plan, ClassName::PlanDownspout)
        .into_iter()
        .find(|&id| {
            matches!(app.world.get(id).unwrap().property("Point"),
                Some(Value::Vector2(p)) if p.y < 0.0)
        })
        .unwrap();
    let Some(Value::Vector2(was)) = app.world.get(spout).unwrap().property("Point").cloned() else {
        panic!()
    };
    app.downspout_click(plan, down(&app, was.x, was.y), down(&app, 20.0, -1.0));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Downspout"));
    let Some(Value::Vector2(now)) = app.world.get(spout).unwrap().property("Point").cloned() else {
        panic!()
    };
    assert!((now.x - 20.0).abs() < 0.6, "{now:?}");

    // None, then Automatic: the marks stay for going back to By Hand.
    app.choose_gutters(plan, roof, GutterChoice::None);
    app.history.seal();
    assert!(!layout(&app).1);
    app.generate_frame();
    assert_eq!(made(&app, "Gutter"), 0);
    app.choose_gutters(plan, roof, GutterChoice::Automatic);
    app.history.seal();
    assert_eq!(layout(&app), (GutterLayout::Automatic, true));
    app.choose_gutters(plan, roof, GutterChoice::ByHand);
    app.history.seal();
    assert_eq!(marks(&app), (2, 2), "the ones placed before, none new");
    // Each step undoes as one.
    for _ in 0..3 {
        app.undo();
    }
    assert_eq!(layout(&app), (GutterLayout::ByHand, true));
    app.undo();
    let Some(Value::Vector2(back)) = app.world.get(spout).unwrap().property("Point").cloned()
    else {
        panic!()
    };
    assert_eq!(back, was);
}

#[test]
fn new_doors_and_windows_take_the_look_picked_in_the_place_panel() {
    use axcenity_procedural::floor_plan::{DoorStyle, Grille};
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.new_looks.door = Some(super::door_styles::Pick::Style(DoorStyle::Craftsman));
    app.new_looks.grille = Some(Grille::Prairie);
    let add = |app: &mut EditorApp, wall, kind| {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind,
            offset: 10.0,
        });
        app.history.seal();
        let id = app.selected.unwrap();
        Plan::of(&app.world, plan)
            .unwrap()
            .openings
            .into_iter()
            .find(|o| o.id == id)
            .unwrap()
    };
    // A glazed preset made as the style picked.
    app.viewport
        .plan
        .pick_preset(OpeningKind::Door, preset_index("Glazed Door"));
    let door = add(&mut app, walls[0], OpeningKind::Door);
    assert_eq!(door.door_style, DoorStyle::Craftsman);
    assert!(!door.glazed);
    let window = add(&mut app, walls[1], OpeningKind::Window);
    assert_eq!(window.grille, Grille::Prairie);
    // None picked: the preset's own look.
    app.new_looks = Default::default();
    let door = add(&mut app, walls[2], OpeningKind::Door);
    assert!(door.glazed, "the Glazed Door preset's own glass");
}
