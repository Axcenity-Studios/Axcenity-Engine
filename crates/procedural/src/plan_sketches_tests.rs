//! Sketches drawn on floor plan items before Bake: a cut on a wall takes
//! its shape out of the wall live, and the sketch follows the wall.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::floor_plan::Plan;
use crate::floor_plan_tests::{assets, floor_plan, wall};
use crate::{Generators, v3};

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    v3(world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap())
}

/// A Sketch in `host` on the face at z -0.5 of a wall along X (facing
/// -Z), with a `w` by `h` rectangle `at` (along, up) on it.
fn sketch_on(
    world: &mut World,
    host: InstanceId,
    at: (f32, f32),
    (w, h): (f32, f32),
) -> InstanceId {
    let sketch = world.create(ClassName::Sketch).unwrap();
    world
        .set_property(
            sketch,
            "Position",
            Value::Vector3(Vector3::new(0.0, 0.0, -0.5)),
        )
        .unwrap();
    // Its up (local Y) out of the face, -Z; its local Z up the wall.
    world
        .set_property(
            sketch,
            "Orientation",
            Value::Vector3(Vector3::new(-90.0, 0.0, 0.0)),
        )
        .unwrap();
    world.set_parent(sketch, Some(host)).unwrap();
    let profile = world.create(ClassName::SketchProfile).unwrap();
    let rectangle = Value::EnumItem(EnumItem {
        enum_name: "SketchShape".to_owned(),
        item: "Rectangle".to_owned(),
    });
    world.set_property(profile, "Shape", rectangle).unwrap();
    world
        .set_property(profile, "Size", Value::Vector2(Vector2::new(w, h)))
        .unwrap();
    world
        .set_property(profile, "Center", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    world.set_parent(profile, Some(sketch)).unwrap();
    sketch
}

/// A Cut Extrude in `sketch` pushing `depth` into what it's drawn on.
fn cut(world: &mut World, sketch: InstanceId, depth: f64) -> InstanceId {
    let extrude = world.create(ClassName::Extrude).unwrap();
    world
        .set_property(extrude, "Distance", Value::Number(-depth))
        .unwrap();
    world
        .set_property(
            extrude,
            "Operation",
            Value::EnumItem(EnumItem {
                enum_name: "ExtrudeOperation".to_owned(),
                item: "Cut".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(extrude, Some(sketch)).unwrap();
    extrude
}

/// The volume the pieces `item` made fill: parts by their boxes, cut
/// pieces by their models.
fn volume(world: &World, assets: &Assets, item: InstanceId) -> f32 {
    axcenity_core::spline::made_children(world, item)
        .into_iter()
        .map(|id| {
            let part = world.get(id).unwrap();
            let size = vector(world, id, "Size");
            match part.property("MeshId") {
                Some(Value::String(mesh)) => {
                    let model = assets.model_blocking(mesh).expect("its model");
                    let mut total = 0.0;
                    for primitive in &model.primitives {
                        for t in primitive.indices.chunks_exact(3) {
                            let [a, b, c] = [t[0], t[1], t[2]]
                                .map(|i| Vec3::from(primitive.positions[i as usize]));
                            total += a.dot(b.cross(c)) / 6.0;
                        }
                    }
                    // Its model is kept in a unit box, stretched to its Size.
                    total * size.element_product()
                }
                _ => {
                    let wedge = matches!(
                        part.property("Shape"),
                        Some(Value::PartType(axcenity_core::PartType::Wedge))
                    );
                    size.element_product() * if wedge { 0.5 } else { 1.0 }
                }
            }
        })
        .sum()
}

fn one_wall() -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let wall = wall(&mut world, plan, (0.0, 0.0), (20.0, 0.0));
    (world, plan, wall)
}

#[test]
fn a_cut_drawn_on_a_wall_takes_its_shape_out_of_the_wall_and_is_kept() {
    let (mut world, _, wall) = one_wall();
    let assets = assets();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let whole = volume(&world, &assets, wall);

    let sketch = sketch_on(&mut world, wall, (10.0, 5.0), (4.0, 3.0));
    cut(&mut world, sketch, 2.0);
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The sketch is the wall's, kept: not made again or thrown away.
    assert_eq!(world.get(sketch).unwrap().parent(), Some(wall));
    assert!(!axcenity_core::spline::is_generated(&world, sketch));
    // 4 by 3 right through the wall, 1 thick.
    let left = volume(&world, &assets, wall);
    assert!((whole - left - 12.0).abs() < 0.05, "{whole} - {left}");
    // The cut piece keeps its name and collides as its shape.
    let cut_piece = axcenity_core::spline::made_children(&world, wall)
        .into_iter()
        .find(|&id| {
            matches!(world.get(id).unwrap().property("MeshId"), Some(Value::String(m)) if m.starts_with(":runtime/plancut"))
        })
        .expect("a cut piece");
    let piece = world.get(cut_piece).unwrap();
    assert_eq!(piece.name(), "Wall");
    assert!(matches!(
        piece.property("CollisionFidelity"),
        Some(Value::EnumItem(item)) if item.item == "PreciseConvexDecomposition"
    ));

    // Made again when the cut changes, and whole again without it.
    world.destroy(sketch).unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let again = volume(&world, &assets, wall);
    assert!((again - whole).abs() < 1e-3, "{again} vs {whole}");
}

#[test]
fn a_sketch_on_a_wall_follows_the_wall_and_stays_where_it_is_put() {
    let (mut world, _, wall) = one_wall();
    let assets = assets();
    let mut generators = Generators::default();
    let sketch = sketch_on(&mut world, wall, (10.0, 5.0), (4.0, 3.0));
    cut(&mut world, sketch, 2.0);
    generators.update(&mut world, &assets);

    // The wall moves 5 along and 3 out: so does the sketch.
    let moved = |world: &mut World, start: (f32, f32), end: (f32, f32)| {
        world
            .set_property(
                wall,
                "Start",
                Value::Vector2(Vector2::new(start.0, start.1)),
            )
            .unwrap();
        world
            .set_property(wall, "End", Value::Vector2(Vector2::new(end.0, end.1)))
            .unwrap();
    };
    moved(&mut world, (5.0, 3.0), (25.0, 3.0));
    generators.update(&mut world, &assets);
    let at = vector(&world, sketch, "Position");
    assert!((at - Vec3::new(5.0, 0.0, 2.5)).length() < 1e-3, "{at}");

    // Turned to run along Z: the sketch turns with it, still on its face.
    moved(&mut world, (5.0, 3.0), (5.0, 23.0));
    generators.update(&mut world, &assets);
    let at = vector(&world, sketch, "Position");
    assert!((at - Vec3::new(5.5, 0.0, 3.0)).length() < 1e-3, "{at}");
    let (_, turn) = crate::sketch::frame(&world, sketch);
    // Its up was out of the wall's right face going along it (-Z); turned
    // with the wall, it still is (+X).
    assert!(
        (turn * Vec3::Y - Vec3::X).length() < 1e-3,
        "{}",
        turn * Vec3::Y
    );

    // Moved by hand, it stays: that's its new place on the wall.
    world
        .set_property(
            sketch,
            "Position",
            Value::Vector3(Vector3::new(5.5, 1.0, 5.0)),
        )
        .unwrap();
    generators.update(&mut world, &assets);
    let at = vector(&world, sketch, "Position");
    assert!((at - Vec3::new(5.5, 1.0, 5.0)).length() < 1e-3, "{at}");
    // And from there it follows the wall again.
    moved(&mut world, (6.0, 3.0), (6.0, 23.0));
    generators.update(&mut world, &assets);
    let at = vector(&world, sketch, "Position");
    assert!((at - Vec3::new(6.5, 1.0, 5.0)).length() < 1e-3, "{at}");
}

#[test]
fn undo_and_redo_of_a_wall_move_leave_the_sketch_on_the_wall() {
    let (mut world, _, wall) = one_wall();
    let assets = assets();
    let mut generators = Generators::default();
    let sketch = sketch_on(&mut world, wall, (10.0, 5.0), (4.0, 3.0));
    generators.update(&mut world, &assets);
    // A step as the editor records one: the world before, the change,
    // the world after (before the sketch has followed).
    let before = world.clone();
    world
        .set_property(wall, "Start", Value::Vector2(Vector2::new(0.0, 4.0)))
        .unwrap();
    world
        .set_property(wall, "End", Value::Vector2(Vector2::new(20.0, 4.0)))
        .unwrap();
    let after = world.clone();
    generators.update(&mut world, &assets);
    assert!((vector(&world, sketch, "Position").z - 3.5).abs() < 1e-3);
    // Undo: back where it was, on the wall where it was.
    world = before.clone();
    generators.update(&mut world, &assets);
    assert!((vector(&world, sketch, "Position").z + 0.5).abs() < 1e-3);
    // Redo: the wall moves again and the sketch with it.
    world = after.clone();
    generators.update(&mut world, &assets);
    assert!((vector(&world, sketch, "Position").z - 3.5).abs() < 1e-3);
}

#[test]
fn a_cut_that_misses_its_wall_says_so_and_a_solid_pulled_out_moves_with_it() {
    let (mut world, _, wall) = one_wall();
    let assets = assets();
    let mut generators = Generators::default();
    // Past the wall's end.
    let sketch = sketch_on(&mut world, wall, (40.0, 5.0), (4.0, 3.0));
    cut(&mut world, sketch, 2.0);
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("doesn't reach")),
        "{problems:?}"
    );

    // A solid pulled out of a wall (a NewBody Extrude) is made where the
    // sketch is, and moves with the wall.
    let (mut world, _, wall) = one_wall();
    let sketch = sketch_on(&mut world, wall, (10.0, 5.0), (2.0, 2.0));
    let extrude = world.create(ClassName::Extrude).unwrap();
    world
        .set_property(extrude, "Distance", Value::Number(1.0))
        .unwrap();
    world.set_parent(extrude, Some(sketch)).unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let body = world.get(extrude).unwrap().children()[0];
    let at = vector(&world, body, "Position");
    assert!((at - Vec3::new(10.0, 5.0, -1.0)).length() < 1e-3, "{at}");
    world
        .set_property(wall, "Start", Value::Vector2(Vector2::new(2.0, 0.0)))
        .unwrap();
    world
        .set_property(wall, "End", Value::Vector2(Vector2::new(22.0, 0.0)))
        .unwrap();
    generators.update(&mut world, &assets);
    let body = world.get(extrude).unwrap().children()[0];
    let at = vector(&world, body, "Position");
    assert!((at - Vec3::new(12.0, 5.0, -1.0)).length() < 1e-3, "{at}");
}

#[test]
fn a_cut_drawn_on_a_floor_opens_a_hole_in_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    crate::floor_plan_tests::square(&mut world, plan);
    let room = crate::floor_plan_tests::room(&mut world, plan, (10.0, 10.0));
    let assets = assets();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let whole = volume(&world, &assets, room);
    // A sketch lying on the floor (its up is up), 2 by 2 in the middle.
    let sketch = world.create(ClassName::Sketch).unwrap();
    world.set_parent(sketch, Some(room)).unwrap();
    let profile = world.create(ClassName::SketchProfile).unwrap();
    world
        .set_property(profile, "Size", Value::Vector2(Vector2::new(2.0, 2.0)))
        .unwrap();
    world
        .set_property(profile, "Center", Value::Vector2(Vector2::new(10.0, 10.0)))
        .unwrap();
    world.set_parent(profile, Some(sketch)).unwrap();
    cut(&mut world, sketch, 5.0);
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let left = volume(&world, &assets, room);
    let floor = Plan::of(&world, plan).unwrap().settings.floor_thickness;
    assert!(
        (whole - left - 4.0 * floor).abs() < 0.05,
        "{whole} - {left}, floor {floor}"
    );
}

#[test]
fn a_trim_swept_round_a_wall_face_stands_out_of_the_wall() {
    use glam::DVec3;
    // Walked as Sweep Around walks it: its right (along × up) out of the loop.
    let round = [
        DVec3::new(3.0, 2.0, -0.5),
        DVec3::new(3.0, 8.0, -0.5),
        DVec3::new(17.0, 8.0, -0.5),
        DVec3::new(17.0, 2.0, -0.5),
    ];
    let up = crate::sketch::path_up(&round, true);
    assert!(up.abs_diff_eq(-DVec3::Z, 1e-9), "{up}");
    // A loop round a top face, and an open path, keep the world's up.
    let top = [
        DVec3::new(0.0, 1.0, 0.0),
        DVec3::new(0.0, 1.0, 4.0),
        DVec3::new(4.0, 1.0, 4.0),
        DVec3::new(4.0, 1.0, 0.0),
    ];
    assert_eq!(crate::sketch::path_up(&top, true), DVec3::Y);
    assert_eq!(crate::sketch::path_up(&round, false), DVec3::Y);
}
