//! Cloth (`Cloth`, advanced physics AP6) drawn as a two-sided sheet
//! through its grid of points, in its `Color`, `Material` and
//! `Transparency`.
//!
//! The points are where physics last left them (`World::soft_shape`, a grid
//! `columns` wide) or, while nothing simulates the cloth (editing), flat
//! below its top edge as it starts (`core::cloth::rest_points`), so it looks
//! the same just before and just after Play starts. Each side has its own
//! corners facing its own way, so both are lit. The mesh keeps its key from
//! frame to frame and only its corners change.

use std::sync::Arc;

use axcenity_core::cloth::{ClothSettings, Grid, Pinned, hang_direction, rest_points};
use axcenity_core::{Instance, InstanceId, Value, World};
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{DrawItem, Shape};

use crate::constraints::attachment_pose;
use crate::ropes::{RopeMesh, Tube, hash_points, material, vec3, vector3};

/// Units one copy of the material's textures covers.
const TEXTURE_UNITS: f32 = 2.0;
/// As `physics::cloths`: a cloth held at its corners is this much wider
/// than the gap between them.
const CORNER_SLACK: f32 = 1.15;

/// Draws the Cloth `cloth` into `items`: nothing if it's off or doesn't
/// have both Attachments on parts.
pub(crate) fn draw_items(
    world: &World,
    id: InstanceId,
    cloth: &Instance,
    items: &mut Vec<DrawItem>,
) {
    let settings = ClothSettings::of(cloth);
    if !settings.enabled {
        return;
    }
    let (points, grid, version) = match world.soft_shape(id) {
        Some(shape) if shape.columns >= 2 && shape.points.len() % shape.columns == 0 => {
            let grid = Grid {
                across: shape.columns,
                down: shape.points.len() / shape.columns,
            };
            let points = shape.points.iter().map(|&p| vec3(p)).collect();
            (points, grid, shape.version)
        }
        _ => {
            let Some((points, grid)) = at_rest(world, cloth, &settings) else {
                return;
            };
            let version = hash_points(&points);
            (points, grid, version)
        }
    };
    if grid.down < 2 {
        return;
    }
    let mut look = material(cloth);
    let transparency = cloth
        .property("Transparency")
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32;
    look.opacity *= (1.0 - transparency).clamp(0.0, 1.0);
    if look.opacity <= 0.0 {
        return;
    }
    let source = RopeMesh {
        key: crate::draw_list::draw_id(("cloth", id.to_bits())),
        version,
        mesh: sheet(&points, grid),
    };
    items.push(DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(source)),
        transform: Mat4::IDENTITY,
        material: look,
        uv_tile: 0.0,
        casts_shadow: true,
        id: crate::draw_list::item_id(id),
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    });
}

/// Where `cloth`'s points are as it starts, and its grid.
pub(crate) fn at_rest(
    world: &World,
    cloth: &Instance,
    settings: &ClothSettings,
) -> Option<(Vec<Vec3>, Grid)> {
    let (start, turn) = attachment_pose(world, cloth, "Attachment0")?;
    let (end, _) = attachment_pose(world, cloth, "Attachment1")?;
    let gap = (end - start).length();
    if gap < 1e-3 {
        return None;
    }
    let width = match settings.pinned {
        Pinned::Edge => gap,
        Pinned::Corners => gap * CORNER_SLACK,
    };
    let grid = settings.grid(width);
    let hang = hang_direction(vector3(start), vector3(end), vector3(turn * Vec3::X));
    let points = rest_points(vector3(start), vector3(end), hang, settings.height, grid);
    Some((points.into_iter().map(vec3).collect(), grid))
}

/// The sheet through `points` (a `grid`), both sides, in world space.
pub(crate) fn sheet(points: &[Vec3], grid: Grid) -> Tube {
    let mut sheet = Tube::default();
    let at = |i: usize, j: usize| points[grid.index(i, j)];
    // How far along its top edge and down each column a point is, for the
    // textures: measured on the sheet, so they stretch with it.
    let mut across = vec![0.0; grid.across];
    for i in 1..grid.across {
        across[i] = across[i - 1] + (at(i, 0) - at(i - 1, 0)).length();
    }
    for (side, facing) in [(0, 1.0), (1, -1.0)] {
        let first = sheet.positions.len() as u32;
        for (i, &edge) in across.iter().enumerate() {
            let mut down = 0.0;
            for j in 0..grid.down {
                if j > 0 {
                    down += (at(i, j) - at(i, j - 1)).length();
                }
                let along = at((i + 1).min(grid.across - 1), j) - at(i.saturating_sub(1), j);
                let below = at(i, (j + 1).min(grid.down - 1)) - at(i, j.saturating_sub(1));
                let normal = along.cross(below).try_normalize().unwrap_or(Vec3::Z) * facing;
                let tangent = along.try_normalize().unwrap_or(Vec3::X);
                sheet.positions.push(at(i, j).to_array());
                sheet.normals.push(normal.to_array());
                sheet.uvs.push([edge / TEXTURE_UNITS, down / TEXTURE_UNITS]);
                sheet
                    .tangents
                    .push([tangent.x, tangent.y, tangent.z, facing]);
            }
        }
        let corner = |i: usize, j: usize| first + grid.index(i, j) as u32;
        for i in 0..grid.across - 1 {
            for j in 0..grid.down - 1 {
                let (a, b) = (corner(i, j), corner(i + 1, j));
                let (c, d) = (corner(i, j + 1), corner(i + 1, j + 1));
                // Counter-clockwise seen from the side the normal faces:
                // a, b, c turn the way `along × below` points.
                if side == 0 {
                    sheet.indices.extend([a, b, c, b, d, c]);
                } else {
                    sheet.indices.extend([a, c, b, b, c, d]);
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Vector3};

    fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
        world.set_property(id, name, value).unwrap();
    }

    fn banner(world: &mut World) -> InstanceId {
        let rail = world.create(ClassName::Part).unwrap();
        world.set_parent(rail, Some(world.workspace())).unwrap();
        set(
            world,
            rail,
            "Position",
            Value::Vector3(Vector3::new(0.0, 10.0, 0.0)),
        );
        let mut ends = Vec::new();
        for x in [-2.0, 2.0] {
            let attachment = world.create(ClassName::Attachment).unwrap();
            world.set_parent(attachment, Some(rail)).unwrap();
            set(
                world,
                attachment,
                "Position",
                Value::Vector3(Vector3::new(x, 0.0, 0.0)),
            );
            ends.push(attachment);
        }
        let cloth = world.create(ClassName::Cloth).unwrap();
        world.set_parent(cloth, Some(world.workspace())).unwrap();
        set(world, cloth, "Attachment0", Value::Instance(Some(ends[0])));
        set(world, cloth, "Attachment1", Value::Instance(Some(ends[1])));
        set(world, cloth, "Height", Value::Number(3.0));
        cloth
    }

    fn drawn(world: &World, id: InstanceId) -> Vec<DrawItem> {
        let mut items = Vec::new();
        draw_items(world, id, world.get(id).unwrap(), &mut items);
        items
    }

    #[test]
    fn an_unsimulated_cloth_hangs_flat_below_its_edge_and_both_sides_face_out() {
        let mut world = World::new();
        let id = banner(&mut world);
        let items = drawn(&world, id);
        assert_eq!(items.len(), 1);
        let Shape::Mesh(mesh) = &items[0].shape else {
            panic!("a mesh");
        };
        // 9 across by 7 down, twice.
        assert_eq!(mesh.positions().len(), 9 * 7 * 2);
        assert_eq!(mesh.indices().len(), 8 * 6 * 6 * 2);
        let ys: Vec<f32> = mesh.positions().iter().map(|p| p[1]).collect();
        let (low, high) = ys
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), &y| {
                (l.min(y), h.max(y))
            });
        assert!(
            (high - 10.0).abs() < 1e-4 && (low - 7.0).abs() < 1e-4,
            "{low} {high}"
        );
        // Each triangle winds the way its corners' normals face.
        for triangle in mesh.indices().chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(mesh.positions()[triangle[k] as usize]));
            let normal = Vec3::from(mesh.normals()[triangle[0] as usize]);
            assert!((b - a).cross(c - a).dot(normal) > 0.0);
        }
        // The two sides face opposite ways.
        let normals = mesh.normals();
        assert!((Vec3::from(normals[0]) + Vec3::from(normals[9 * 7])).length() < 1e-4);
    }

    #[test]
    fn a_simulated_cloth_draws_its_points_and_a_see_through_one_shows_through() {
        let mut world = World::new();
        let id = banner(&mut world);
        let rest = drawn(&world, id);
        let points: Vec<Vector3> = (0..3)
            .flat_map(|i| (0..2).map(move |j| Vector3::new(i as f32, -(j as f32), 0.0)))
            .collect();
        let shape = axcenity_core::rope::SoftShape {
            points,
            version: 9,
            columns: 3,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
        set(&mut world, id, "Transparency", Value::Number(0.25));
        let items = drawn(&world, id);
        let (Shape::Mesh(simulated), Shape::Mesh(resting)) = (&items[0].shape, &rest[0].shape)
        else {
            panic!("meshes");
        };
        assert_eq!(simulated.positions().len(), 3 * 2 * 2);
        assert_eq!(simulated.version(), 9);
        assert_eq!(simulated.key(), resting.key());
        assert!((items[0].material.opacity - 0.75).abs() < 1e-5);
        set(&mut world, id, "Enabled", Value::Bool(false));
        assert!(drawn(&world, id).is_empty());
    }
}
