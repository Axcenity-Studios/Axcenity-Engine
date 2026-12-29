//! The Material tool's dropper: whole objects, one face, pick up, floor
//! plans, one undo step a click.

use axcenity_core::{ClassName, InstanceId, Material, Value};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::app::tests::{copy_of_example, inserted, part};
use crate::tree::Insertable;
use crate::viewport::floor_plan::PlanAction;

fn spot(part: InstanceId, normal: Vec3, app: &EditorApp) -> DropSpot {
    let position = app
        .world
        .get(part)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    DropSpot {
        part,
        point: Vec3::new(position.x, position.y, position.z),
        normal,
    }
}

fn material(app: &EditorApp, id: InstanceId, key: &str) -> Option<Value> {
    app.world.get(id).unwrap().property(key).cloned()
}

fn paint_layers(app: &EditorApp, id: InstanceId) -> Vec<InstanceId> {
    let Some(paint) = axcenity_procedural::paint_frame::surface_paint_in(&app.world, id) else {
        return Vec::new();
    };
    app.world.get(paint).unwrap().children().to_vec()
}

#[test]
fn a_click_gives_the_whole_part_a_built_in_material_and_keeps_its_colour() {
    let folder = copy_of_example("touched", "dropper-whole");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    let colour = material(&app, pad, "Color");
    app.history.seal();
    app.drop_material(
        &spot(pad, Vec3::Y, &app),
        &PickedMaterial::BuiltIn(Material::Brick),
    );
    assert_eq!(
        material(&app, pad, "Material"),
        Some(Value::Material(Material::Brick))
    );
    assert_eq!(
        material(&app, pad, "Color"),
        colour,
        "a material keeps the part's colour"
    );
    assert_eq!(app.history.undo_label(), Some("Material Brick"));
    assert_eq!(
        app.material_shelf.recent[0],
        PickedMaterial::BuiltIn(Material::Brick)
    );
    app.undo();
    assert_ne!(
        material(&app, pad, "Material"),
        Some(Value::Material(Material::Brick))
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn an_alt_click_picks_up_and_never_drops_the_loaded_material() {
    let folder = copy_of_example("touched", "dropper-alt");
    let mut app = EditorApp::new(Some(&folder));
    app.tool = crate::gizmo::Tool::Material;
    let pad = part(&app, "Pad");
    let before = material(&app, pad, "Material");
    app.dropper.loaded = Some(PickedMaterial::BuiltIn(Material::Marble));
    app.dropper.hover = Some(spot(pad, Vec3::Y, &app));
    // Alt held: the Scene view's own pass picks up; the click drops nothing.
    app.dropper.alt = true;
    assert!(
        app.material_dropper_clicked(pad),
        "the click is the dropper's"
    );
    assert_eq!(material(&app, pad, "Material"), before);
    // Without Alt the same click drops.
    app.dropper.alt = false;
    assert!(
        app.material_dropper_clicked(pad),
        "so it doesn't select too"
    );
    assert_eq!(
        material(&app, pad, "Material"),
        Some(Value::Material(Material::Marble))
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn one_face_covers_only_the_clicked_side_as_surface_paint_in_one_step() {
    let folder = copy_of_example("touched", "dropper-face");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    app.dropper.reach = Reach::OneFace;
    app.history.seal();
    let top = spot(pad, Vec3::Y, &app);
    app.drop_material(&top, &PickedMaterial::BuiltIn(Material::Concrete));
    let layers = paint_layers(&app, pad);
    assert_eq!(layers.len(), 1);
    assert_eq!(
        material(&app, layers[0], "Material"),
        Some(Value::Material(Material::Concrete))
    );
    // The top shows grass; a side keeps the part's own look.
    let frame = axcenity_procedural::paint_frame::frame_of(&app.world, pad).unwrap();
    let paint = axcenity_procedural::paint_frame::surface_paint_in(&app.world, pad).unwrap();
    let mask = axcenity_procedural::paint_frame::mask_of(&app.world, paint);
    let on_top = frame.half * Vec3::new(0.2, 1.0, -0.3);
    let on_side = frame.half * Vec3::new(1.0, 0.1, 0.2);
    assert!(mask.shares_at(on_top.to_array(), [0.0, 1.0, 0.0])[1] > 0.99);
    assert!(mask.shares_at(on_side.to_array(), [1.0, 0.0, 0.0])[0] > 0.99);
    // Picking up from the top gives grass back; the part is still its own.
    let mut top_point = top;
    top_point.point = frame.to_world(on_top);
    assert_eq!(
        material_at(&app.world, &top_point),
        Some(PickedMaterial::BuiltIn(Material::Concrete))
    );
    assert_eq!(
        app.history.undo_label(),
        Some("Material Concrete on a face")
    );
    // The face keeps the part's colour, as a whole-object drop does.
    assert_eq!(
        material(&app, layers[0], "Color"),
        material(&app, pad, "Color")
    );
    // The same material again changes nothing and makes no undo step.
    app.history.seal();
    let before = app.world.clone();
    app.drop_material(&top, &PickedMaterial::BuiltIn(Material::Concrete));
    assert_eq!(paint_layers(&app, pad).len(), 1);
    assert_eq!(
        app.world.get(paint).unwrap().property("Data"),
        before.get(paint).unwrap().property("Data")
    );
    app.undo();
    assert!(paint_layers(&app, pad).is_empty());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_second_face_of_the_same_material_shares_its_layer() {
    let folder = copy_of_example("touched", "dropper-faces");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    app.dropper.reach = Reach::OneFace;
    let brick = PickedMaterial::File("assets/materials/Brick.material.json".into());
    app.drop_material(&spot(pad, Vec3::Y, &app), &brick);
    app.drop_material(&spot(pad, Vec3::X, &app), &brick);
    let layers = paint_layers(&app, pad);
    assert_eq!(layers.len(), 1);
    assert_eq!(
        material(&app, layers[0], "MaterialVariant"),
        Some(Value::String("assets/materials/Brick.material.json".into()))
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_click_on_a_selected_part_covers_the_whole_selection() {
    let folder = copy_of_example("touched", "dropper-selection");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    let other = inserted(
        &mut app,
        Insertable::Part(axcenity_core::PartType::Block),
        None,
    );
    app.selection = vec![pad, other];
    app.history.seal();
    app.drop_material(
        &spot(pad, Vec3::Y, &app),
        &PickedMaterial::BuiltIn(Material::Marble),
    );
    for id in [pad, other] {
        assert_eq!(
            material(&app, id, "Material"),
            Some(Value::Material(Material::Marble))
        );
    }
    app.undo();
    assert_ne!(
        material(&app, other, "Material"),
        Some(Value::Material(Material::Marble))
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_model_has_no_faces_so_one_face_covers_it_whole_and_says_so() {
    let mut world = axcenity_core::World::new();
    let mesh = world.create(ClassName::MeshPart).unwrap();
    world.set_parent(mesh, Some(world.workspace())).unwrap();
    let spot = DropSpot {
        part: mesh,
        point: Vec3::ZERO,
        normal: Vec3::Y,
    };
    let found = reached(
        &world,
        &mut ReachCache::default(),
        &spot,
        Reach::OneFace,
        &[],
        &[],
    );
    assert_eq!(found.covers, vec![Cover::Whole(mesh)]);
    assert!(found.note.is_some());
}

#[test]
fn on_a_floor_plan_a_floor_goes_to_its_room_and_one_face_of_a_wall_stays_after_remaking() {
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
    let child = |app: &EditorApp, of: InstanceId, class: ClassName| {
        app.world
            .get(of)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&id| app.world.get(id).unwrap().class() == class)
            .unwrap()
    };
    let room = child(&app, plan, ClassName::PlanRoom);
    let wall = child(&app, plan, ClassName::PlanWall);
    let floor = app.world.get(room).unwrap().children()[0];
    // Whole object: the room keeps a built-in floor.
    app.drop_material(
        &spot(floor, Vec3::Y, &app),
        &PickedMaterial::BuiltIn(Material::Marble),
    );
    assert_eq!(
        material(&app, room, "FloorMaterial"),
        Some(Value::Material(Material::Marble))
    );
    // This face: the wall's paint, which the plan keeps.
    app.dropper.reach = Reach::OneFace;
    let piece = app.world.get(wall).unwrap().children()[0];
    let side = spot(piece, Vec3::Z, &app);
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &side,
        Reach::OneFace,
        &[],
        &[],
    );
    assert!(
        matches!(found.covers[..], [Cover::Side { owner, .. }] if owner == wall),
        "{found:?}"
    );
    app.drop_material(&side, &PickedMaterial::BuiltIn(Material::Brick));
    assert_eq!(paint_layers(&app, wall).len(), 1);
    app.generate_frame();
    assert_eq!(paint_layers(&app, wall).len(), 1, "the plan keeps it");
    app.undo();
    assert!(paint_layers(&app, wall).is_empty());
}

#[test]
fn one_face_of_a_plan_wall_covers_only_its_rooms_side_in_that_rooms_colour() {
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
    // A wall across the middle: a room each side.
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.generate_frame();
    let of = |app: &EditorApp, class: ClassName| -> Vec<InstanceId> {
        app.world
            .get(plan)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&id| app.world.get(id).unwrap().class() == class)
            .collect()
    };
    let rooms = of(&app, ClassName::PlanRoom);
    assert_eq!(rooms.len(), 2, "two rooms");
    let pink = axcenity_core::Color3::new(0.9, 0.6, 0.7);
    for &room in &rooms {
        let _ = app
            .world
            .set_property(room, "PaintWalls", Value::Bool(true));
        let _ = app
            .world
            .set_property(room, "WallPaint", Value::Color3(pink));
    }
    app.generate_frame();
    app.history.seal();
    // The front wall (0,0) to (20,0): its inside face borders both rooms.
    let front = of(&app, ClassName::PlanWall)[0];
    let frame = axcenity_procedural::paint_frame::frame_of(&app.world, front).unwrap();
    let thickness = 2.0 * frame.half.z.min(frame.half.x);
    let origin = app
        .world
        .get(plan)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap_or_default();
    let inside = |x: f32| Vec3::new(origin.x + x, origin.y + 2.0, origin.z + thickness / 2.0);
    let piece = app.world.get(front).unwrap().children()[0];
    app.dropper.reach = Reach::OneFace;
    let at = DropSpot {
        part: piece,
        point: inside(5.0),
        normal: Vec3::Z,
    };
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &at,
        Reach::OneFace,
        &[],
        &[],
    );
    assert!(
        matches!(found.covers[..], [Cover::Side { owner, .. }] if owner == front),
        "{found:?}"
    );
    app.drop_material(&at, &PickedMaterial::BuiltIn(Material::Brick));
    let layers = paint_layers(&app, front);
    assert_eq!(layers.len(), 1);
    // In the room's colour, not plain.
    assert_eq!(
        material(&app, layers[0], "Color"),
        Some(Value::Color3(pink))
    );
    let paint = axcenity_procedural::paint_frame::surface_paint_in(&app.world, front).unwrap();
    let mask = axcenity_procedural::paint_frame::mask_of(&app.world, paint);
    let share = |x: f32| {
        let local = frame.to_local(inside(x));
        mask.shares_at(local.to_array(), [0.0, 0.0, 1.0])[1]
    };
    assert!(share(5.0) > 0.99, "this room's side is brick");
    assert!(share(15.0) < 0.01, "the next room's side isn't");
}

#[test]
fn the_dropper_panel_fits_a_260_point_column() {
    let folder = copy_of_example("touched", "dropper-panel");
    let mut app = EditorApp::new(Some(&folder));
    let pad = part(&app, "Pad");
    app.selection = vec![pad];
    app.selected = Some(pad);
    app.dropper.loaded = Some(PickedMaterial::BuiltIn(Material::Brick));
    app.material_shelf
        .used(&PickedMaterial::BuiltIn(Material::Brick));
    let ctx = crate::theme::test_context();
    let mut width = 0.0;
    for _ in 0..3 {
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            let ctx = ui.ctx().clone();
            width = egui::Area::new(egui::Id::new("panel"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(&ctx, |ui| {
                    ui.set_max_width(260.0);
                    app.material_tool_panel(ui)
                })
                .response
                .rect
                .width();
        });
    }
    assert!(width <= 262.0, "{width} wide");
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(snapshots).join("material-dropper-panel.png");
        crate::snapshot::snapshot(
            &path,
            egui::vec2(290.0, 760.0),
            vec![Vec::new(); 20],
            |ui| {
                egui::Frame::popup(ui.style())
                    .corner_radius(0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_max_width(260.0);
                        app.material_tool_panel(ui);
                    });
            },
        );
    }
    let _ = std::fs::remove_dir_all(folder);
}
