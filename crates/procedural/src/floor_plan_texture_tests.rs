//! A room's floor is cut into blocks and wedges; their textures have to
//! line up into one floor, not turn and jump from piece to piece.

use axcenity_core::{Value, Vector3, World};
use glam::{Quat, Vec2, Vec3};

use crate::building::TILE_SIZE;
use crate::floor_plan_tests::{floor_plan, make, room, wall};
use crate::{rotation_from_orientation, v3};

/// Where the renderer puts the texture (in copies) at `point`, a corner
/// of `part`'s up face, the way `render::mesh` lays out the built-in
/// shapes' texture coordinates and `scene` places a part's maps (turned
/// about the middle of a copy by TextureRotation, then slid by
/// TextureOffset). Fails if the up face shows its texture mirrored.
fn drawn(rotation: Quat, size: Vec3, wedge: bool, degrees: f32, offset: Vec2, local: Vec3) -> Vec2 {
    let half = size / 2.0;
    let faces: &[(Vec3, Vec3, Vec3)] = if wedge {
        // Both triangular sides: U along Z and V along Y from the front
        // bottom corner.
        &[(Vec3::X, Vec3::Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y)]
    } else {
        &[
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ]
    };
    let &(normal, u, v) = faces
        .iter()
        .find(|(n, ..)| (rotation * *n).y > 0.999)
        .expect("a face looking up");
    assert!(
        (rotation * u).cross(rotation * v).y > 0.0,
        "the up face shows its texture mirrored"
    );
    let corner = (normal - u - v) * half;
    let uv = Vec2::new((local - corner).dot(u), (local - corner).dot(v)) / TILE_SIZE;
    // `scene::material::turn_maps`, from no turn and no offset.
    let mut turn = 0.0;
    let mut slide = Vec2::ZERO;
    if degrees.rem_euclid(360.0) != 0.0 {
        let r = degrees.to_radians();
        let (sin, cos) = r.sin_cos();
        let m = Vec2::splat(0.5);
        let p = slide - m;
        slide = Vec2::new(p.x * cos + p.y * sin, p.y * cos - p.x * sin) + m;
        turn = r;
    }
    slide += offset / TILE_SIZE;
    let (sin, cos) = f32::sin_cos(turn);
    Vec2::new(uv.x * cos + uv.y * sin, uv.y * cos - uv.x * sin) + slide
}

#[test]
fn a_floor_cut_into_wedges_shows_one_unbroken_texture() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let (at, yaw) = (Vec3::new(3.7, 2.0, -5.1), 30.0);
    world
        .set_property(
            plan,
            "Position",
            Value::Vector3(Vector3::new(at.x, at.y, at.z)),
        )
        .unwrap();
    world
        .set_property(
            plan,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, yaw, 0.0)),
        )
        .unwrap();
    // A room with a slanted corner, so its floor is triangles.
    let corners = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 14.0),
        (12.0, 22.0),
        (0.0, 22.0),
    ];
    for i in 0..corners.len() {
        wall(
            &mut world,
            plan,
            corners[i],
            corners[(i + 1) % corners.len()],
        );
    }
    let id = room(&mut world, plan, (8.0, 8.0));
    world
        .set_property(
            id,
            "FloorMaterial",
            Value::Material(axcenity_core::Material::WoodPlanks),
        )
        .ok();
    make(&mut world);
    let to_plan = rotation_from_orientation(Vec3::new(0.0, yaw, 0.0)).inverse();
    let mut pieces = 0;
    let mut wedges = 0;
    for &child in world.get(id).unwrap().children() {
        let part = world.get(child).unwrap();
        if part.name() != "Floor" {
            continue;
        }
        pieces += 1;
        let vector = |name| v3(part.property(name).unwrap().as_vector3().unwrap());
        let (center, size) = (vector("Position"), vector("Size"));
        let rotation = rotation_from_orientation(vector("Orientation"));
        let wedge = matches!(
            part.property("Shape"),
            Some(Value::PartType(axcenity_core::PartType::Wedge))
        );
        wedges += usize::from(wedge);
        let degrees = part
            .property("TextureRotation")
            .unwrap()
            .as_number()
            .unwrap() as f32;
        let offset = part
            .property("TextureOffset")
            .unwrap()
            .as_vector2()
            .unwrap();
        let offset = Vec2::new(offset.x, offset.y);
        let half = size / 2.0;
        // The up face's corners (a wedge's: the ones on its slab's top).
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let local = Vec3::new(sx, sy, sz) * half;
                    let world_point = center + rotation * local;
                    if (world_point.y - (at.y + 0.0)).abs() > 1e-3 {
                        continue;
                    }
                    if wedge && sy > 0.0 && sz < 0.0 {
                        continue; // Not a corner of the wedge's triangle.
                    }
                    let on_plan = to_plan * (world_point - at);
                    let wanted = Vec2::new(on_plan.z, on_plan.x) / TILE_SIZE;
                    let got = drawn(rotation, size, wedge, degrees, offset, local);
                    let apart = got - wanted;
                    let whole = apart - apart.round();
                    assert!(
                        whole.abs().max_element() < 1e-3,
                        "a floor piece's texture is off by {apart} copies at {world_point}"
                    );
                }
            }
        }
    }
    assert!(
        wedges >= 2,
        "the slanted room's floor is wedges ({pieces} pieces)"
    );
}
