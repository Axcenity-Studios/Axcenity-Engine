use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use axcenity_render::Camera;
use axcenity_render::glam::Vec3;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn placed(world: &mut World, class: ClassName, at: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    id
}

fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 30.0, 40.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 50.0,
    }
}

#[test]
fn a_water_volume_with_ground_under_it_draws_with_that_ground_and_another_without() {
    let mut world = World::new();
    // A pool to Y 0 with a shelf in it, and one beside it with nothing.
    placed(
        &mut world,
        ClassName::WaterVolume,
        Vector3::new(0.0, -5.0, 0.0),
        Vector3::new(30.0, 10.0, 30.0),
    );
    let shelf = placed(
        &mut world,
        ClassName::Part,
        Vector3::new(5.0, -2.0, 0.0),
        Vector3::new(10.0, 2.0, 10.0),
    );
    set(&mut world, shelf, "Anchored", Value::Bool(true));
    set(&mut world, shelf, "Shape", Value::PartType(PartType::Block));
    placed(
        &mut world,
        ClassName::WaterVolume,
        Vector3::new(40.0, -5.0, 0.0),
        Vector3::new(20.0, 10.0, 20.0),
    );
    let assets = Assets::new(std::env::temp_dir().join("axcenity-water-ground-draw"));
    let list = crate::build_draw_list(&world, &assets, camera());
    let waters: Vec<_> = list
        .items
        .iter()
        .filter(|item| item.material.water.is_some())
        .collect();
    assert_eq!(waters.len(), 2);
    let with: Vec<_> = waters
        .iter()
        .filter_map(|item| item.material.water_ground.as_ref())
        .collect();
    assert_eq!(with.len(), 1, "only the pool with a shelf has ground");
    let ground = with[0];
    // The map covers the shelf (X 0 to 10, Z -5 to 5) and a little more.
    assert!(
        ground.min[0] < 0.0 && ground.min[0] > -3.0,
        "{:?}",
        ground.min
    );
    assert!(
        ground.size[0] > 10.0 && ground.size[0] < 14.0,
        "{:?}",
        ground.size
    );
    let (width, height) = ground.texture.size();
    assert_eq!(ground.texture.rgba().len(), (width * height * 4) as usize);
    // Its middle is 1 deep.
    let middle = ((height / 2) * width + width / 2) as usize * 4;
    let kept = f32::from(ground.texture.rgba()[middle]) / 255.0;
    let depth = axcenity_core::water::ground::decode(kept).unwrap();
    assert!((depth - 1.0).abs() < 0.05, "{depth}");
}

#[test]
fn a_big_seas_tiles_all_carry_its_ground() {
    let mut world = World::new();
    placed(
        &mut world,
        ClassName::WaterVolume,
        Vector3::new(0.0, -10.0, 0.0),
        Vector3::new(4000.0, 20.0, 4000.0),
    );
    let beach = placed(
        &mut world,
        ClassName::Part,
        Vector3::new(0.0, -1.0, 30.0),
        Vector3::new(80.0, 4.0, 20.0),
    );
    set(&mut world, beach, "Anchored", Value::Bool(true));
    let assets = Assets::new(std::env::temp_dir().join("axcenity-water-ground-tiles"));
    let list = crate::build_draw_list(&world, &assets, camera());
    let tiles: Vec<_> = list
        .items
        .iter()
        .filter(|item| item.material.water.is_some())
        .collect();
    assert!(tiles.len() > 50, "{} tiles", tiles.len());
    assert!(
        tiles
            .iter()
            .all(|tile| tile.material.water_ground.is_some())
    );
}
