//! The dropper's reaches: This wall, This room, Joined parts and
//! Everywhere cover what they say, and the hover shows the same list.

use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::app::EditorApp;
use crate::app::material_dropper::DropSpot;
use crate::app::tests::inserted;
use crate::tree::Insertable;
use crate::viewport::floor_plan::PlanAction;

/// A 20 by 20 plan split by a wall at x = 10: two rooms.
fn two_rooms(app: &mut EditorApp) -> InstanceId {
    let plan = inserted(app, Insertable::FloorPlan, None);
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
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.generate_frame();
    app.history.seal();
    plan
}

fn of(app: &EditorApp, plan: InstanceId, class: ClassName) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == class)
        .collect()
}

/// The plan's wall from `start` to `end`, either way round.
fn wall(app: &EditorApp, plan: InstanceId, start: Vec2, end: Vec2) -> InstanceId {
    let ends = |id: InstanceId| {
        let get = |key| match app.world.get(id).unwrap().property(key) {
            Some(Value::Vector2(v)) => Vec2::new(v.x, v.y),
            _ => Vec2::ZERO,
        };
        (get("Start"), get("End"))
    };
    of(app, plan, ClassName::PlanWall)
        .into_iter()
        .find(|&id| {
            let (a, b) = ends(id);
            (a == start && b == end) || (a == end && b == start)
        })
        .unwrap()
}

/// A spot on the inside face of the front wall (0,0) to (20,0), `x`
/// along it.
fn on_front(app: &EditorApp, plan: InstanceId, x: f32) -> DropSpot {
    let front = wall(app, plan, Vec2::ZERO, Vec2::new(20.0, 0.0));
    let frame = paint_frame::frame_of(&app.world, front).unwrap();
    let origin = app
        .world
        .get(plan)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap_or_default();
    DropSpot {
        part: app.world.get(front).unwrap().children()[0],
        point: Vec3::new(origin.x + x, origin.y + 2.0, origin.z + frame.half.z),
        normal: Vec3::Z,
    }
}

fn owners(found: &Reached) -> Vec<InstanceId> {
    let mut out: Vec<InstanceId> = found
        .covers
        .iter()
        .filter_map(|cover| match cover {
            Cover::Side { owner, .. } => Some(*owner),
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn this_wall_covers_both_sides_of_one_wall_and_no_other() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let front = wall(&app, plan, Vec2::ZERO, Vec2::new(20.0, 0.0));
    let spot = on_front(&app, plan, 5.0);
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &spot,
        Reach::Wall,
        &[],
        &[],
    );
    assert_eq!(owners(&found), vec![front], "{found:?}");
    let faces: Vec<Face> = found
        .covers
        .iter()
        .filter_map(|cover| match cover {
            Cover::Side { face, .. } => Some(*face),
            _ => None,
        })
        .collect();
    assert!(
        faces.contains(&Face::PosZ) && faces.contains(&Face::NegZ),
        "{faces:?}"
    );
    app.dropper.reach = Reach::Wall;
    app.drop_material(&spot, &PickedMaterial::BuiltIn(Material::Brick));
    assert_eq!(app.history.undo_label(), Some("Material Brick on a wall"));
    assert!(paint_frame::surface_paint_in(&app.world, front).is_some());
    let back = wall(&app, plan, Vec2::new(20.0, 20.0), Vec2::new(0.0, 20.0));
    assert!(paint_frame::surface_paint_in(&app.world, back).is_none());
}

#[test]
fn this_room_covers_its_side_of_every_wall_round_it_or_its_floor() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let spot = on_front(&app, plan, 5.0);
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &spot,
        Reach::Room,
        &[],
        &[],
    );
    // The left room: the front, back, left and middle walls, not the right.
    let mut round = vec![
        wall(&app, plan, Vec2::ZERO, Vec2::new(20.0, 0.0)),
        wall(&app, plan, Vec2::new(20.0, 20.0), Vec2::new(0.0, 20.0)),
        wall(&app, plan, Vec2::new(0.0, 20.0), Vec2::ZERO),
        wall(&app, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)),
    ];
    round.sort();
    assert_eq!(owners(&found), round, "{found:?}");
    let room = found.room.expect("the room it's in");
    assert!(of(&app, plan, ClassName::PlanRoom).contains(&room));
    // One undo step covers them all; the middle wall only on this side.
    app.dropper.reach = Reach::Room;
    app.drop_material(&spot, &PickedMaterial::BuiltIn(Material::Brick));
    assert_eq!(app.history.undo_label(), Some("Material Brick on a room"));
    let middle = wall(&app, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0));
    let frame = paint_frame::frame_of(&app.world, middle).unwrap();
    let paint = paint_frame::surface_paint_in(&app.world, middle).unwrap();
    let mask = paint_frame::mask_of(&app.world, paint);
    let side = |x: f32| {
        let origin = app
            .world
            .get(plan)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap_or_default();
        let point = Vec3::new(origin.x + x, origin.y + 2.0, origin.z + 10.0);
        let normal = Vec3::new((x - 10.0).signum(), 0.0, 0.0);
        mask.shares_at(
            frame.to_local(point).to_array(),
            frame.direction_to_local(normal).to_array(),
        )[1]
    };
    assert!(side(10.0 - frame.half.z) > 0.99, "the left room's side");
    assert!(side(10.0 + frame.half.z) < 0.01, "not the right room's");
    app.undo();
    assert!(paint_frame::surface_paint_in(&app.world, middle).is_none());
    // On a floor: that room's floor.
    let rooms = of(&app, plan, ClassName::PlanRoom);
    let floor = app.world.get(rooms[0]).unwrap().children()[0];
    let on_floor = DropSpot {
        part: floor,
        point: Vec3::ZERO,
        normal: Vec3::Y,
    };
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &on_floor,
        Reach::Room,
        &[],
        &[],
    );
    assert_eq!(found.covers, vec![Cover::Whole(floor)]);
}

fn block(world: &mut World, at: [f32; 3], size: [f32; 3], material: Material) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    let v = |p: [f32; 3]| Value::Vector3(Vector3::new(p[0], p[1], p[2]));
    world.set_property(id, "Position", v(at)).unwrap();
    world.set_property(id, "Size", v(size)).unwrap();
    world
        .set_property(id, "Material", Value::Material(material))
        .unwrap();
    id
}

fn wholes(found: &Reached) -> Vec<InstanceId> {
    let mut out: Vec<InstanceId> = found
        .covers
        .iter()
        .filter_map(|cover| match cover {
            Cover::Whole(id) => Some(*id),
            _ => None,
        })
        .collect();
    out.sort();
    out
}

#[test]
fn joined_parts_spread_through_touching_parts_in_the_same_material() {
    let mut world = World::new();
    let a = block(&mut world, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0], Material::Wood);
    let b = block(&mut world, [2.0, 0.0, 0.0], [2.0, 2.0, 2.0], Material::Wood);
    let c = block(&mut world, [2.0, 2.0, 0.0], [2.0, 2.0, 2.0], Material::Wood);
    // Touches c, but it's brick: Joined stops there.
    let _brick = block(
        &mut world,
        [4.0, 2.0, 0.0],
        [2.0, 2.0, 2.0],
        Material::Brick,
    );
    // Wood, but a gap away.
    let _apart = block(
        &mut world,
        [10.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
        Material::Wood,
    );
    let spot = DropSpot {
        part: a,
        point: Vec3::ZERO,
        normal: Vec3::Y,
    };
    let found = reached(
        &world,
        &mut ReachCache::default(),
        &spot,
        Reach::Joined,
        &[],
        &[],
    );
    let mut want = vec![a, b, c];
    want.sort();
    assert_eq!(wholes(&found), want);
}

#[test]
fn turned_boxes_touch_only_where_they_really_meet() {
    let frame = |position: Vec3, turn: f32| PaintFrame {
        position,
        rotation: axcenity_render::glam::Quat::from_rotation_y(turn),
        half: Vec3::ONE,
        model: false,
    };
    let still = frame(Vec3::ZERO, 0.0);
    // Turned 45°, its corner reaches 1.41 out: at 2.3 it misses the
    // first's face, though their boxes on the world's axes overlap.
    assert!(!touching(
        &still,
        &frame(Vec3::new(2.3, 0.0, 2.3), 0.785),
        0.02
    ));
    assert!(touching(
        &still,
        &frame(Vec3::new(2.4, 0.0, 0.0), 0.785),
        0.02
    ));
    assert!(!touching(
        &still,
        &frame(Vec3::new(2.5, 0.0, 0.0), 0.785),
        0.02
    ));
}

#[test]
fn everywhere_swaps_every_surface_in_that_material_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    let a = block(
        &mut app.world,
        [0.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
        Material::Brick,
    );
    let b = block(
        &mut app.world,
        [9.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
        Material::Brick,
    );
    let plain = block(
        &mut app.world,
        [20.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
        Material::Slate,
    );
    // Brick painted on one side of the slate part.
    let pick = PickedMaterial::BuiltIn(Material::Brick);
    let painted = crate::app::material_dropper::fill_face(
        &mut app.world,
        plain,
        Face::PosY,
        Vec3::new(20.0, 1.0, 0.0),
        &pick,
    );
    assert_eq!(painted, crate::app::material_dropper::Fill::Covered);
    app.history.seal();
    let spot = DropSpot {
        part: a,
        point: Vec3::ZERO,
        normal: Vec3::Y,
    };
    let found = reached(
        &app.world,
        &mut ReachCache::default(),
        &spot,
        Reach::Everywhere,
        &[],
        &[],
    );
    assert_eq!(found.material, Some(pick));
    let layers = found
        .covers
        .iter()
        .filter(|cover| matches!(cover, Cover::Layer(_)))
        .count();
    assert_eq!(layers, 1, "{found:?}");
    let mut want = vec![a, b];
    want.sort();
    assert_eq!(wholes(&found), want);
    app.dropper.reach = Reach::Everywhere;
    app.drop_material(&spot, &PickedMaterial::BuiltIn(Material::Marble));
    let material = |app: &EditorApp, id| app.world.get(id).unwrap().property("Material").cloned();
    let marble = Some(Value::Material(Material::Marble));
    assert_eq!(material(&app, a), marble);
    assert_eq!(material(&app, b), marble);
    assert_eq!(
        material(&app, plain),
        Some(Value::Material(Material::Slate))
    );
    let paint = paint_frame::surface_paint_in(&app.world, plain).unwrap();
    let layer = app.world.get(paint).unwrap().children()[0];
    assert_eq!(material(&app, layer), marble);
    assert_eq!(app.history.undo_label(), Some("Material Marble everywhere"));
    app.undo();
    assert_eq!(material(&app, a), Some(Value::Material(Material::Brick)));
    let layer = app.world.get(paint).unwrap().children()[0];
    assert_eq!(
        material(&app, layer),
        Some(Value::Material(Material::Brick))
    );
}

#[test]
fn the_picker_lists_what_the_world_uses_most_first() {
    let mut world = World::new();
    for x in 0..3 {
        block(
            &mut world,
            [x as f32 * 5.0, 0.0, 0.0],
            [1.0; 3],
            Material::Brick,
        );
    }
    block(&mut world, [30.0, 0.0, 0.0], [1.0; 3], Material::Marble);
    let mut shelf = crate::app::material_picker::MaterialShelf::default();
    let used = shelf.in_world(&world).to_vec();
    assert_eq!(used[0], PickedMaterial::BuiltIn(Material::Brick));
    assert!(used.contains(&PickedMaterial::BuiltIn(Material::Marble)));
}
