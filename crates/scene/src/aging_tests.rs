//! Weatherings' looks on draw items, and kept items following them.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Material as PartMaterial, Value, Vector3, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, DrawList};

use crate::{Poses, TerrainCache, build_draw_list_posed};

fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 20.0, 60.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    }
}

fn child(world: &mut World, parent: InstanceId, class: ClassName) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn part_at(world: &mut World, parent: InstanceId, y: f32, material: PartMaterial) -> InstanceId {
    let part = child(world, parent, ClassName::Part);
    set(world, part, "Material", Value::Material(material));
    set(
        world,
        part,
        "Size",
        Value::Vector3(Vector3::new(4.0, 2.0, 4.0)),
    );
    set(
        world,
        part,
        "Position",
        Value::Vector3(Vector3::new(0.0, y, 0.0)),
    );
    part
}

fn draw(world: &World, cache: &mut TerrainCache) -> DrawList {
    // One Assets for every frame: another makes every kept item again.
    thread_local! {
        static ASSETS: Assets = Assets::default();
    }
    ASSETS.with(|assets| build_draw_list_posed(world, assets, camera(), &Poses::new(), cache))
}

fn aging_of(list: &DrawList, at_y: f32) -> Option<axcenity_render::Aging> {
    list.items
        .iter()
        .find(|item| (item.transform.w_axis.y - at_y).abs() < 0.01)
        .expect("an item there")
        .material
        .aging
}

/// A house of a brick foundation (bottom at y 0), a metal gutter and a
/// glass pane, aged by a Weathering in it, beside a shed with none.
fn house() -> (World, InstanceId) {
    let mut world = World::new();
    let workspace = world.workspace();
    let house = child(&mut world, workspace, ClassName::Model);
    part_at(&mut world, house, 1.0, PartMaterial::Brick);
    part_at(&mut world, house, 8.0, PartMaterial::Metal);
    part_at(&mut world, house, 5.0, PartMaterial::Glass);
    part_at(&mut world, workspace, 20.0, PartMaterial::Brick);
    let weathering = child(&mut world, house, ClassName::Weathering);
    set(&mut world, weathering, "Age", Value::Number(1.0));
    set(&mut world, weathering, "Moss", Value::Number(1.0));
    set(&mut world, weathering, "Rust", Value::Number(1.0));
    (world, weathering)
}

#[test]
fn a_weathering_ages_what_its_in_by_each_parts_material() {
    let (world, _) = house();
    let list = draw(&world, &mut TerrainCache::for_one_frame());
    let brick = aging_of(&list, 1.0).expect("the foundation is aged");
    assert_eq!((brick.moss, brick.rust, brick.peel), (1.0, 0.0, 0.0));
    // Damp rises from the house's bottom, not each part's.
    assert_eq!(brick.ground, Some(0.0));
    let gutter = aging_of(&list, 8.0).unwrap();
    assert_eq!(gutter.rust, 1.0);
    assert_eq!(gutter.ground, Some(0.0));
    let pane = aging_of(&list, 5.0).unwrap();
    assert_eq!((pane.moss, pane.rust), (0.0, 0.0));
    assert!(pane.grime > 0.0);
    assert_eq!(aging_of(&list, 20.0), None, "the shed has no Weathering");
}

#[test]
fn lightings_weathering_ages_the_whole_world_from_each_items_foot() {
    let (mut world, weathering) = house();
    let lighting = world.lighting();
    world.set_parent(weathering, Some(lighting)).unwrap();
    let list = draw(&world, &mut TerrainCache::for_one_frame());
    let shed = aging_of(&list, 20.0).expect("the shed is aged too");
    assert_eq!(shed.ground, None);
    let workspace = world.workspace();
    let off = child(&mut world, workspace, ClassName::Weathering);
    set(&mut world, off, "Enabled", Value::Bool(false));
    let list = draw(&world, &mut TerrainCache::for_one_frame());
    assert_eq!(
        aging_of(&list, 20.0),
        None,
        "a Weathering that's off keeps what it's in new"
    );
}

#[test]
fn kept_items_follow_their_weathering() {
    let (mut world, weathering) = house();
    let mut cache = TerrainCache::new();
    cache.set_retained_draw_list(true);
    let first = draw(&world, &mut cache);
    assert_eq!(aging_of(&first, 1.0).unwrap().moss, 1.0);
    // Four parts, the house and the Weathering.
    assert_eq!(cache.draw_cache.rebuilt_last_frame(), 6);
    draw(&world, &mut cache);
    assert_eq!(cache.draw_cache.rebuilt_last_frame(), 0, "nothing changed");

    set(&mut world, weathering, "Moss", Value::Number(0.25));
    let edited = draw(&world, &mut cache);
    assert_eq!(aging_of(&edited, 1.0).unwrap().moss, 0.25);

    // Raised off the ground, the house's damp comes with it.
    let house = world.get(weathering).unwrap().parent().unwrap();
    for part in world.get(house).unwrap().children().to_vec() {
        if let Some(Value::Vector3(at)) = world.get(part).unwrap().property("Position").cloned() {
            set(
                &mut world,
                part,
                "Position",
                Value::Vector3(Vector3::new(at.x, at.y + 3.0, at.z)),
            );
        }
    }
    // Its bottom is measured again within REMEASURE_FRAMES.
    let mut raised = draw(&world, &mut cache);
    for _ in 0..super::REMEASURE_FRAMES {
        raised = draw(&world, &mut cache);
    }
    assert_eq!(aging_of(&raised, 4.0).unwrap().ground, Some(3.0));

    world.destroy(weathering).unwrap();
    let gone = draw(&world, &mut cache);
    assert_eq!(aging_of(&gone, 4.0), None);
}

#[test]
fn a_mesh_part_whose_model_names_a_built_in_material_ages_as_that() {
    use axcenity_assets::{Model, ModelMaterial, Primitive};
    let assets = Assets::default();
    // One square, its material named for built-in Brick (as a floor plan's
    // swept trim and a roof covering's ridge tiles are).
    let square = Primitive::new(
        vec![
            [-1.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
        ],
        vec![[0.0, 1.0, 0.0]; 4],
        vec![[0.0, 0.0]; 4],
        vec![0, 2, 1, 0, 3, 2],
        ModelMaterial {
            name: PartMaterial::Brick.model_material_name(),
            ..ModelMaterial::default()
        },
    );
    assets.insert(
        ":runtime/brick-square.glb",
        Model::from_primitives_with_collision(vec![square], Vec::new()).unwrap(),
    );
    let (mut world, _) = house();
    let workspace = world.workspace();
    let house = world.get(workspace).unwrap().children()[0];
    let mesh = child(&mut world, house, ClassName::MeshPart);
    set(
        &mut world,
        mesh,
        "MeshId",
        Value::String(":runtime/brick-square.glb".into()),
    );
    set(
        &mut world,
        mesh,
        "Size",
        Value::Vector3(Vector3::new(2.0, 0.2, 2.0)),
    );
    set(
        &mut world,
        mesh,
        "Position",
        Value::Vector3(Vector3::new(0.0, 12.0, 0.0)),
    );
    let list = build_draw_list_posed(
        &world,
        &assets,
        camera(),
        &Poses::new(),
        &mut TerrainCache::for_one_frame(),
    );
    let aged = aging_of(&list, 12.0).expect("the model is aged");
    // As brick: mossy, never rusty (a model of unknown materials rusts).
    assert_eq!((aged.moss, aged.rust, aged.peel), (1.0, 0.0, 0.0));
}

#[test]
fn paint_peels_to_what_a_parts_under_paint_names() {
    let mut world = World::new();
    let workspace = world.workspace();
    let fence = child(&mut world, workspace, ClassName::Model);
    // Painted plaster, painted wood (a picket fence: Plastic paint over
    // wood) and bare wood.
    part_at(&mut world, fence, 1.0, PartMaterial::Plastic);
    let painted = part_at(&mut world, fence, 4.0, PartMaterial::Plastic);
    world
        .set_attribute(
            painted,
            axcenity_core::weathering::UNDER_PAINT,
            Some(Value::String("Wood".into())),
        )
        .unwrap();
    // Painted wood is a picket, tall and thin.
    set(
        &mut world,
        painted,
        "Size",
        Value::Vector3(Vector3::new(0.25, 2.0, 0.06)),
    );
    part_at(&mut world, fence, 7.0, PartMaterial::Wood);
    // A rail, long and turned to run along z.
    let rail = part_at(&mut world, fence, 10.0, PartMaterial::Wood);
    set(
        &mut world,
        rail,
        "Size",
        Value::Vector3(Vector3::new(6.0, 0.2, 0.1)),
    );
    set(
        &mut world,
        rail,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
    );
    let weathering = child(&mut world, fence, ClassName::Weathering);
    set(&mut world, weathering, "Age", Value::Number(1.0));
    set(&mut world, weathering, "PeelingPaint", Value::Number(1.0));
    let list = draw(&world, &mut TerrainCache::for_one_frame());
    let plaster = aging_of(&list, 1.0).unwrap();
    assert!(plaster.peel > 0.0 && !plaster.wood_under);
    assert_eq!(plaster.grain, None, "plaster has no grain");
    let painted_wood = aging_of(&list, 4.0).unwrap();
    assert!(painted_wood.wood_under, "{painted_wood:?}");
    assert_eq!(painted_wood.peel, plaster.peel, "it peels as paint does");
    // Its grain runs along its longest side: up the picket, along the rail.
    // (As long as half the piece.)
    let up = painted_wood.grain.expect("a grain");
    assert!((up[1].abs() - 1.0).abs() < 0.01, "{up:?}");
    assert!(aging_of(&list, 7.0).unwrap().wood_under);
    let along = aging_of(&list, 10.0).unwrap().grain.expect("a grain");
    assert!((along[2].abs() - 3.0).abs() < 0.01, "{along:?}");
}

#[test]
fn painted_steel_keeps_its_paint_and_rusts_a_little() {
    let mut world = World::new();
    let workspace = world.workspace();
    let house = child(&mut world, workspace, ClassName::Model);
    // An air conditioner's casing: SmoothPlastic paint over sheet steel.
    let casing = part_at(&mut world, house, 1.0, PartMaterial::SmoothPlastic);
    world
        .set_attribute(
            casing,
            axcenity_core::weathering::UNDER_PAINT,
            Some(Value::String("Steel".into())),
        )
        .unwrap();
    part_at(&mut world, house, 4.0, PartMaterial::SmoothPlastic);
    let weathering = child(&mut world, house, ClassName::Weathering);
    set(&mut world, weathering, "Age", Value::Number(1.0));
    let list = draw(&world, &mut TerrainCache::for_one_frame());
    let steel = aging_of(&list, 1.0).unwrap();
    assert!(steel.steel_under && !steel.wood_under, "{steel:?}");
    assert_eq!(steel.peel, 0.0, "its paint holds");
    assert!(steel.rust > 0.0 && steel.grime > 0.0, "{steel:?}");
    let plain = aging_of(&list, 4.0).unwrap();
    assert!(plain.peel > 0.0 && !plain.steel_under && plain.rust == 0.0);
}
