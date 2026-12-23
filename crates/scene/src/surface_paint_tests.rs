use super::*;
use crate::{Poses, TerrainCache, build_draw_list, build_draw_list_posed};
use axcenity_core::surface_paint::{Bounds, Dab};
use axcenity_core::{Material as PartMaterial, Vector3};
use axcenity_render::Camera;

fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 2.0, 12.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 50.0,
    }
}

/// A wall 8 by 3 by 0.4, turned a quarter about Y, with a SurfacePaint of
/// two layers: moss painted in the middle of its +Z side.
fn painted_wall(world: &mut World) -> (InstanceId, InstanceId) {
    let wall = world.create(ClassName::Part).unwrap();
    world.set_parent(wall, Some(world.workspace())).unwrap();
    world
        .set_property(wall, "Size", Value::Vector3(Vector3::new(8.0, 3.0, 0.4)))
        .unwrap();
    world
        .set_property(
            wall,
            "Position",
            Value::Vector3(Vector3::new(1.0, 1.5, -2.0)),
        )
        .unwrap();
    world
        .set_property(
            wall,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    world
        .set_property(wall, "Material", Value::Material(PartMaterial::Concrete))
        .unwrap();
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    world.set_parent(paint, Some(wall)).unwrap();
    for kind in [PartMaterial::Brick, PartMaterial::Slate] {
        let layer = world.create(ClassName::PaintLayer).unwrap();
        world
            .set_property(layer, "Material", Value::Material(kind))
            .unwrap();
        world.set_parent(layer, Some(paint)).unwrap();
    }
    stroke(world, paint, [0.0, 0.0, 0.2], 2);
    (wall, paint)
}

/// Paints a dab of `layer` at `center` (the wall's frame) on its +Z side.
fn stroke(world: &mut World, paint: InstanceId, center: [f32; 3], layer: usize) {
    let data = world
        .get(paint)
        .unwrap()
        .property("Data")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let mut mask = PaintMask::decode(&data, 16.0).unwrap();
    let bounds = Bounds {
        min: [-4.0, -1.5, -0.2],
        max: [4.0, 1.5, 0.2],
    };
    mask.dab(
        &Dab {
            center,
            normal: [0.0, 0.0, 1.0],
            radius: 1.0,
            strength: 1.0,
            hardness: 0.8,
            layer,
            erase: false,
        },
        Some(&bounds),
    );
    world
        .set_property(paint, "Data", Value::String(mask.encode()))
        .unwrap();
}

fn wall_item(world: &World) -> DrawItem {
    let list = build_draw_list(world, &Assets::default(), camera());
    list.items
        .into_iter()
        .find(|item| item.casts_shadow && item.material.water.is_none())
        .expect("the wall is drawn")
}

#[test]
fn a_painted_part_is_drawn_with_its_own_look_and_its_layers_over_it() {
    let mut world = World::new();
    painted_wall(&mut world);
    let item = wall_item(&world);
    let surface = item.material.terrain.as_ref().expect("drawn as layers");
    let layers = &surface.layers;
    assert!(layers.on_mesh, "placed on the part, not the world");
    assert_eq!(layers.layers.len(), 3, "its own look, then two layers");
    assert!(
        layers.layers[0].mesh_uv,
        "its own look at its own coordinates"
    );
    assert!(
        layers.layers[0].base_color_texture.is_some(),
        "concrete's maps"
    );
    assert!(!layers.layers[1].mesh_uv && layers.layers[1].triplanar);
    // The transform only turns and moves: the mesh is at the wall's size.
    let Shape::Mesh(mesh) = &item.shape else {
        panic!("a mesh of its own");
    };
    let scale = item.transform.to_scale_rotation_translation().0;
    assert!((scale - Vec3::ONE).abs().max_element() < 1e-4, "{scale}");
    let widest = mesh
        .positions()
        .iter()
        .fold(Vec3::ZERO, |most, &p| most.max(Vec3::from(p).abs()));
    assert!(
        (widest - Vec3::new(4.0, 1.5, 0.2)).abs().max_element() < 1e-4,
        "{widest}"
    );
    // A box: each side's corners apart, so 24 corners, 12 triangles.
    assert_eq!(mesh.positions().len(), 24);
    assert_eq!(mesh.indices().len(), 36);
    // The second layer (slate) is painted on the +Z side's middle, and
    // nowhere on the back.
    let weights = &surface.weights;
    let (width, height) = weights[0].size();
    let low = weights[0].rgba();
    let at = |uv: [f32; 2]| {
        let x = ((uv[0] * width as f32) as u32).min(width - 1);
        let y = ((uv[1] * height as f32) as u32).min(height - 1);
        let i = ((y * width + x) * 4) as usize;
        [low[i], low[i + 2]]
    };
    // The middle of each big side, from its four corners' coordinates.
    let middle_of = |z: f32| {
        let corners: Vec<[f32; 2]> = mesh
            .positions()
            .iter()
            .zip(mesh.uvs())
            .zip(mesh.normals())
            .filter(|((p, _), n)| (p[2] - z).abs() < 1e-4 && n[2].abs() > 0.9)
            .map(|((_, uv), _)| *uv)
            .collect();
        assert_eq!(corners.len(), 4);
        let sum = corners
            .iter()
            .fold([0.0; 2], |s, c| [s[0] + c[0], s[1] + c[1]]);
        [sum[0] / 4.0, sum[1] / 4.0]
    };
    let front = at(middle_of(0.2));
    assert!(
        front[1] > 240 && front[0] < 15,
        "the second layer in front: {front:?}"
    );
    let back = at(middle_of(-0.2));
    assert_eq!(back, [255, 0], "the back is the wall's own look");
}

#[test]
fn a_part_without_paint_layers_or_an_enabled_surface_paint_draws_as_it_always_did() {
    let mut world = World::new();
    let (_, paint) = painted_wall(&mut world);
    world
        .set_property(paint, "Enabled", Value::Bool(false))
        .unwrap();
    assert!(wall_item(&world).material.terrain.is_none(), "switched off");

    let mut world = World::new();
    let (_, paint) = painted_wall(&mut world);
    world
        .set_property(paint, "Data", Value::String(String::new()))
        .unwrap();
    assert!(wall_item(&world).material.terrain.is_none(), "no paint");

    let mut world = World::new();
    let (_, paint) = painted_wall(&mut world);
    for layer in world.get(paint).unwrap().children().to_vec() {
        world.destroy(layer).unwrap();
    }
    assert!(wall_item(&world).material.terrain.is_none(), "no layers");
}

#[test]
fn a_stroke_keeps_the_mesh_and_sends_new_weights() {
    let mut world = World::new();
    let (_, paint) = painted_wall(&mut world);
    let mut cache = Cache(TerrainCache::default(), Poses::new());
    let assets = Assets::default();
    let first = cache
        .draw(&world, &assets)
        .items
        .into_iter()
        .find(|item| item.material.terrain.is_some())
        .unwrap();
    stroke(&mut world, paint, [2.5, 0.5, 0.2], 1);
    let second = cache
        .draw(&world, &assets)
        .items
        .into_iter()
        .find(|item| item.material.terrain.is_some())
        .expect("a kept item is made again when its paint changes");
    let key = |item: &DrawItem| match &item.shape {
        Shape::Mesh(mesh) => mesh.key(),
        _ => 0,
    };
    assert_eq!(key(&first), key(&second), "the same mesh");
    let weights = |item: &DrawItem| item.material.terrain.as_ref().unwrap().weights[0].key();
    assert_ne!(weights(&first), weights(&second), "new weights");
}

#[test]
fn a_huge_part_is_drawn_coarser_but_keeps_its_paint() {
    let mut world = World::new();
    let (wall, paint) = painted_wall(&mut world);
    world
        .set_property(
            wall,
            "Size",
            Value::Vector3(Vector3::new(400.0, 3.0, 400.0)),
        )
        .unwrap();
    let item = wall_item(&world);
    let surface = item.material.terrain.as_ref().expect("still painted");
    let (width, height) = surface.weights[0].size();
    assert!(
        (width as usize) * (height as usize) <= MOST_TEXELS * 2,
        "{width}×{height}"
    );
    // The mask itself is as fine as ever.
    let data = world
        .get(paint)
        .unwrap()
        .property("Data")
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(PaintMask::decode(data, 16.0).unwrap().detail(), 16.0);
}

/// A host's kept cache, drawing frame after frame.
struct Cache(TerrainCache, Poses);

impl Cache {
    fn draw(&mut self, world: &World, assets: &Assets) -> axcenity_render::DrawList {
        build_draw_list_posed(world, assets, camera(), &self.1, &mut self.0)
    }
}

/// A square floor plan room (walls 20 long) with its pieces made.
fn plan_room(world: &mut World) -> (InstanceId, Vec<InstanceId>, InstanceId) {
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
    let walls = (0..4)
        .map(|i| {
            let wall = world.create(ClassName::PlanWall).unwrap();
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            for (name, (x, y)) in [("Start", from), ("End", to)] {
                world
                    .set_property(
                        wall,
                        name,
                        Value::Vector2(axcenity_core::Vector2::new(x, y)),
                    )
                    .unwrap();
            }
            world.set_parent(wall, Some(plan)).unwrap();
            wall
        })
        .collect();
    let room = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(
            room,
            "Point",
            Value::Vector2(axcenity_core::Vector2::new(10.0, 10.0)),
        )
        .unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    axcenity_procedural::Generators::default().update(world, &Assets::default());
    (plan, walls, room)
}

/// How many of the items drawn are painted.
fn painted_items(list: &axcenity_render::DrawList) -> usize {
    list.items
        .iter()
        .filter(|item| item.material.terrain.is_some())
        .count()
}

#[test]
fn a_room_s_wall_paint_and_a_wall_s_brushed_paint_draw_on_its_pieces() {
    let mut world = World::new();
    let (_, walls, room) = plan_room(&mut world);
    let mut cache = Cache(TerrainCache::default(), Poses::new());
    let assets = Assets::default();
    assert_eq!(painted_items(&cache.draw(&world, &assets)), 0);
    // Turning on the room's paint redraws the kept wall pieces painted,
    // though the plan makes the same pieces.
    world
        .set_property(room, "PaintWalls", Value::Bool(true))
        .unwrap();
    axcenity_procedural::Generators::default().update(&mut world, &assets);
    let list = cache.draw(&world, &assets);
    let pieces: usize = walls
        .iter()
        .map(|&wall| axcenity_core::spline::made_children(&world, wall).len())
        .sum();
    assert!(painted_items(&list) >= pieces, "every piece of the walls");
    let item = list
        .items
        .iter()
        .find(|item| item.material.terrain.is_some())
        .unwrap();
    let layers = &item.material.terrain.as_ref().unwrap().layers.layers;
    assert_eq!(layers.len(), 2, "its own look, then the room's paint");
    // Brushing onto a wall adds its layer over the room's.
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    let layer = world.create(ClassName::PaintLayer).unwrap();
    world.set_parent(layer, Some(paint)).unwrap();
    world.set_parent(paint, Some(walls[0])).unwrap();
    let frame = paint_frame::frame_of(&world, walls[0]).unwrap();
    let mut mask = PaintMask::new(4.0);
    let (min, max) = frame.bounds().rect(Face::NegZ);
    mask.fill(Face::NegZ, min, max, 1, 1.0, false);
    world
        .set_property(paint, "Detail", Value::Number(4.0))
        .unwrap();
    world
        .set_property(paint, "Data", Value::String(mask.encode()))
        .unwrap();
    let list = cache.draw(&world, &assets);
    let most = list
        .items
        .iter()
        .filter_map(|item| item.material.terrain.as_ref())
        .map(|surface| surface.layers.layers.len())
        .max();
    assert_eq!(most, Some(3), "own look, room paint, brushed layer");
}

#[test]
fn a_weathering_ages_each_painted_layer_by_its_own_material() {
    let mut world = World::new();
    let (wall, paint) = painted_wall(&mut world);
    // A metal layer too: rust where it's painted, none on the brick.
    let metal = world.create(ClassName::PaintLayer).unwrap();
    world
        .set_property(metal, "Material", Value::Material(PartMaterial::Metal))
        .unwrap();
    world.set_parent(metal, Some(paint)).unwrap();
    let weathering = world.create(ClassName::Weathering).unwrap();
    for (name, value) in [("Age", 1.0), ("Moss", 1.0), ("Rust", 1.0)] {
        world
            .set_property(weathering, name, Value::Number(value))
            .unwrap();
    }
    world
        .set_parent(weathering, Some(world.workspace()))
        .unwrap();
    let item = wall_item(&world);
    let layers = &item
        .material
        .terrain
        .as_ref()
        .expect("still painted")
        .layers;
    // Its own look (Concrete), brick, slate, metal.
    assert_eq!(layers.aging.len(), 4, "{:?}", layers.aging);
    let [concrete, brick, _, metal] = [0, 1, 2, 3].map(|i| layers.aging[i]);
    assert!(brick.moss > 0.0 && brick.rust == 0.0, "{brick:?}");
    assert!(metal.rust > 0.0, "{metal:?}");
    assert!(concrete.moss > 0.0);
    // Damp rises from the wall's foot (its bottom, at y 0).
    assert!(layers.aging.iter().all(|aging| aging.ground == Some(0.0)));
    let _ = wall;
}

#[test]
fn a_models_sides_are_split_by_the_slices_of_its_paint() {
    // Two squares facing +Z, one 3 units behind the other, as one mesh.
    struct Two;
    impl MeshSource for Two {
        fn key(&self) -> u64 {
            9100
        }
        fn positions(&self) -> &[[f32; 3]] {
            &[
                [-1.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, 1.0, 0.0],
                [-1.0, -1.0, -3.0],
                [1.0, -1.0, -3.0],
                [1.0, 1.0, -3.0],
                [-1.0, 1.0, -3.0],
            ]
        }
        fn normals(&self) -> &[[f32; 3]] {
            &[[0.0, 0.0, 1.0]; 8]
        }
        fn uvs(&self) -> &[[f32; 2]] {
            &[[0.0; 2]; 8]
        }
        fn tangents(&self) -> &[[f32; 4]] {
            &[[1.0, 0.0, 0.0, 1.0]; 8]
        }
        fn indices(&self) -> &[u32] {
            &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]
        }
    }
    let source = corners_of(&Shape::Mesh(Arc::new(Two))).unwrap();
    let mut world = World::new();
    let (wall, _) = painted_wall(&mut world);
    let mut item = wall_item(&world);
    item.shape = Shape::Mesh(Arc::new(Two));
    item.transform = Mat4::IDENTITY;
    // Paint on the front square only, as the brush paints a model.
    let mut mask = PaintMask::new(4.0);
    let dab = Dab {
        center: [0.0, 0.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        radius: 0.8,
        strength: 1.0,
        hardness: 0.5,
        layer: 1,
        erase: false,
    };
    for _ in 0..4 {
        mask.dab(&dab, None);
    }
    let painted = painted_mesh(&source, &item, Mat4::IDENTITY, &mask, (wall, 0)).expect("a mesh");
    // Each square has its own rect, so the back one reads its own slice.
    let fronts: Vec<&Rect> = painted
        .rects
        .iter()
        .filter(|r| r.face == Face::PosZ)
        .collect();
    assert_eq!(fronts.len(), 2, "one per slice");
    assert_ne!(fronts[0].z, fronts[1].z);
}
