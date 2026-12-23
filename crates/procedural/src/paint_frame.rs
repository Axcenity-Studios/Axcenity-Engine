//! Where a SurfacePaint's paint lies (scene paint, `docs/rendering/surface-paint.md`):
//! the frame and box of what it's in. A part's paint lies in the part's
//! own frame (`Position`, `Orientation`, its `Size` as the box). A floor
//! plan wall's lies in the wall's frame, X along it from its middle, Y up,
//! Z across it, so every piece the wall is made of, round its doors and
//! windows, shares one paint, and the paint stays as the plan makes them
//! again. `scene` draws with it, `script` and the editor's brush paint with
//! it, and Bake carries it onto the baked parts ([`carry`]).

use axcenity_core::surface_paint::{Bounds, DEFAULT_DETAIL, Face, MAX_PAINT_LAYERS, PaintMask};
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, World};
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::floor_plan::{Layout, Plan, plan_of, room_paint};
use crate::{rotation_from_orientation, v3};

/// A paint's frame and box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintFrame {
    pub position: Vec3,
    pub rotation: Quat,
    /// Half the box's size, round its middle.
    pub half: Vec3,
    /// A model (MeshPart) is painted without its box: its surfaces aren't
    /// only on it.
    pub model: bool,
}

impl PaintFrame {
    /// From the frame to the world.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position)
    }

    pub fn bounds(&self) -> Bounds {
        Bounds {
            min: (-self.half).to_array(),
            max: self.half.to_array(),
        }
    }

    /// A world point in the frame.
    pub fn to_local(&self, point: Vec3) -> Vec3 {
        self.rotation.inverse() * (point - self.position)
    }

    /// A world direction in the frame.
    pub fn direction_to_local(&self, direction: Vec3) -> Vec3 {
        self.rotation.inverse() * direction
    }

    pub fn to_world(&self, point: Vec3) -> Vec3 {
        self.position + self.rotation * point
    }
}

/// Whether a SurfacePaint in an Instance of `class` paints it: a part
/// (not a terrain) or a floor plan wall.
pub fn paints(class: ClassName) -> bool {
    (class.is_base_part() && class != ClassName::Terrain) || class == ClassName::PlanWall
}

/// The frame the paint of `owner` (a part or a PlanWall) lies in.
pub fn frame_of(world: &World, owner: InstanceId) -> Option<PaintFrame> {
    let instance = world.get(owner)?;
    if instance.class() == ClassName::PlanWall {
        return wall_frame(world, owner);
    }
    if !paints(instance.class()) {
        return None;
    }
    let vector = |name| instance.property(name).and_then(Value::as_vector3).map(v3);
    let size = vector("Size").unwrap_or_default();
    Some(PaintFrame {
        position: vector("Position")?,
        rotation: rotation_from_orientation(vector("Orientation").unwrap_or_default()),
        half: size / 2.0,
        model: instance.class().has_model(),
    })
}

/// A floor plan wall's frame: X along it from its middle, Y up from the
/// middle of its height (it runs down through the floor), Z across it.
/// The box reaches a thickness past each end, over its mitred corners.
fn wall_frame(world: &World, wall: InstanceId) -> Option<PaintFrame> {
    let plan = Plan::of(world, plan_of(world, wall)?)?;
    let read = &plan.walls[plan.wall_index(wall)?];
    let base = -plan.settings.floor_thickness;
    let direction = read.direction();
    let middle = (read.start + read.end) / 2.0;
    let turn = rotation_from_orientation(Vec3::new(0.0, plan.settings.turn, 0.0));
    let along = Quat::from_rotation_y((-direction.y).atan2(direction.x));
    let up = (base + read.height) / 2.0;
    Some(PaintFrame {
        position: plan.settings.origin + turn * Vec3::new(middle.x, up, middle.y),
        rotation: turn * along,
        half: Vec3::new(
            read.length() / 2.0 + read.thickness,
            (read.height - base) / 2.0,
            read.thickness / 2.0,
        ),
        model: false,
    })
}

/// A room's paint on a floor plan wall, in the wall's frame: the side of
/// its box and the stretch of that side covered (units on its grid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomFill {
    pub face: Face,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub color: Color3,
}

/// Where the paint of the rooms round `wall` (a PlanWall) lies on it:
/// each room with PaintWalls on covers the wall's face toward it, from the
/// floor up to its ceiling, in its WallPaint. It's drawn under what's
/// brushed onto the wall, so it follows the rooms as the plan changes.
pub fn room_fills(world: &World, wall: InstanceId) -> Vec<RoomFill> {
    let Some(plan) = plan_of(world, wall).and_then(|plan| Plan::of(world, plan)) else {
        return Vec::new();
    };
    if plan.rooms.iter().all(|room| room.paint.is_none()) {
        return Vec::new();
    }
    let (Some(index), Some(frame)) = (plan.wall_index(wall), wall_frame(world, wall)) else {
        return Vec::new();
    };
    let read = &plan.walls[index];
    let along = read.direction();
    let length = read.length();
    let turn = rotation_from_orientation(Vec3::new(0.0, plan.settings.turn, 0.0));
    let on_plan = |point: Vec2, up: f32| {
        frame.to_local(plan.settings.origin + turn * Vec3::new(point.x, up, point.y))
    };
    let layout = Layout::of(&plan);
    let mut out = Vec::new();
    for painted in room_paint(&plan, &layout) {
        let span = painted.b - painted.a;
        if span.length() < 0.01 {
            continue;
        }
        let d = span.normalize();
        let normal = d.perp();
        // Along this wall, half its thickness off its middle.
        if along.perp_dot(d).abs() > 1e-3
            || ((read.start - painted.a).dot(normal) + read.thickness / 2.0).abs() > 0.05
        {
            continue;
        }
        // Only as far as this wall's box reaches.
        let at = |point: Vec2| (point - read.start).dot(along);
        let (from, to) = (at(painted.a), at(painted.b));
        let (from, to) = (
            from.min(to).max(-read.thickness),
            from.max(to).min(length + read.thickness),
        );
        if to - from < 0.01 {
            continue;
        }
        let (start, end) = (read.start + along * from, read.start + along * to);
        let side = frame.direction_to_local(turn * Vec3::new(normal.x, 0.0, normal.y));
        let face = Face::facing(side.to_array());
        let [u0, v0] = face.coords(on_plan(start, 0.0).to_array());
        let [u1, v1] = face.coords(on_plan(end, painted.top).to_array());
        out.push(RoomFill {
            face,
            min: [u0.min(u1), v0.min(v1)],
            max: [u0.max(u1), v0.max(v1)],
            color: painted.color,
        });
    }
    out
}

/// `fills` as a mask at `detail`, with one layer per colour (layer 1
/// first, at most `most` of them; fills of colours past that are left
/// out), and those colours.
pub fn room_mask(fills: &[RoomFill], detail: f32, most: usize) -> (PaintMask, Vec<Color3>) {
    let mut mask = PaintMask::new(detail);
    let mut colors: Vec<Color3> = Vec::new();
    for fill in fills {
        let layer = match colors.iter().position(|&color| color == fill.color) {
            Some(index) => index + 1,
            None if colors.len() < most => {
                colors.push(fill.color);
                colors.len()
            }
            None => continue,
        };
        mask.fill(fill.face, fill.min, fill.max, layer, 1.0, false);
    }
    (mask, colors)
}

/// The Instance whose paint covers `part`: the part itself if it has a
/// SurfacePaint, else the generator that made it (a floor plan wall) if
/// that has one.
pub fn paint_owner(world: &World, part: InstanceId) -> Option<InstanceId> {
    if surface_paint_in(world, part).is_some() {
        return Some(part);
    }
    let parent = world.get(part)?.parent()?;
    let class = world.get(parent)?.class();
    (class == ClassName::PlanWall && surface_paint_in(world, parent).is_some()).then_some(parent)
}

/// The first SurfacePaint in `owner`.
pub fn surface_paint_in(world: &World, owner: InstanceId) -> Option<InstanceId> {
    world.get(owner)?.children().iter().copied().find(|&child| {
        world
            .get(child)
            .is_some_and(|instance| instance.class() == ClassName::SurfacePaint)
    })
}

/// The mask in the SurfacePaint `paint`.
pub fn mask_of(world: &World, paint: InstanceId) -> PaintMask {
    let instance = world.get(paint);
    let detail = instance
        .and_then(|paint| paint.property("Detail"))
        .and_then(Value::as_number)
        .map_or(DEFAULT_DETAIL, |detail| detail as f32);
    instance
        .and_then(|paint| paint.property("Data"))
        .and_then(Value::as_str)
        .and_then(|data| PaintMask::decode(data, detail))
        .unwrap_or_else(|| PaintMask::new(detail))
}

/// Gives `part`, baked out of `owner` (a floor plan wall), the paint on
/// the owner as it lies on the part, in the part's own frame, so it looks
/// the same once baked: a SurfacePaint with a PaintLayer for each colour of
/// the rooms' paint (in SmoothPlastic, as the wall draws it), then copies
/// of the owner's own SurfacePaint's layers. Does nothing where none of
/// it is on the part. Returns whether it gave the part paint.
pub fn carry(world: &mut World, owner: InstanceId, part: InstanceId) -> bool {
    let (Some(from), Some(to)) = (frame_of(world, owner), frame_of(world, part)) else {
        return false;
    };
    let paint = surface_paint_in(world, owner).filter(|&paint| {
        world
            .get(paint)
            .and_then(|paint| paint.property("Enabled"))
            .and_then(Value::as_bool)
            != Some(false)
    });
    let own = paint.map(|paint| mask_of(world, paint));
    let detail = own.as_ref().map_or(DEFAULT_DETAIL, PaintMask::detail);
    let layers: Vec<InstanceId> = paint.map_or_else(Vec::new, |paint| {
        world.get(paint).map_or_else(Vec::new, |instance| {
            instance
                .children()
                .iter()
                .copied()
                .filter(|&child| {
                    world
                        .get(child)
                        .is_some_and(|layer| layer.class() == ClassName::PaintLayer)
                })
                .take(MAX_PAINT_LAYERS)
                .collect()
        })
    });
    let fills = if world.get(owner).map(|o| o.class()) == Some(ClassName::PlanWall) {
        room_fills(world, owner)
    } else {
        Vec::new()
    };
    let (rooms, colors) = room_mask(&fills, detail, MAX_PAINT_LAYERS - layers.len());
    let mask = match &own {
        Some(own) => own.over(&rooms, colors.len()),
        None => rooms,
    };
    if mask.is_empty() {
        return false;
    }
    let moved = mask.resampled(&to.bounds(), detail, |point, normal| {
        let world_point = to.to_world(Vec3::from(point));
        let world_normal = to.rotation * Vec3::from(normal);
        (
            from.to_local(world_point).to_array(),
            from.direction_to_local(world_normal).to_array(),
        )
    });
    if moved.is_empty() {
        return false;
    }
    let Ok(copy) = world.create(ClassName::SurfacePaint) else {
        return false;
    };
    let _ = world.set_name(copy, "SurfacePaint");
    let _ = world.set_property(copy, "Detail", Value::Number(detail.into()));
    let _ = world.set_property(copy, "Data", Value::String(moved.encode()));
    for color in colors {
        let Ok(layer) = world.create(ClassName::PaintLayer) else {
            continue;
        };
        let _ = world.set_name(layer, "Wall Paint");
        let _ = world.set_property(layer, "Material", Value::Material(Material::SmoothPlastic));
        let _ = world.set_property(layer, "Color", Value::Color3(color));
        let _ = world.set_parent(layer, Some(copy));
    }
    for layer in layers {
        if let Some(layer) = copy_tree(world, layer) {
            let _ = world.set_parent(layer, Some(copy));
        }
    }
    world.set_parent(copy, Some(part)).is_ok()
}

/// A copy of `id` and everything in it, outside the tree.
fn copy_tree(world: &mut World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    let class = instance.class();
    let name = instance.name().to_owned();
    let properties: Vec<(String, Value)> = instance
        .properties()
        .map(|(name, value)| (name.to_owned(), value.clone()))
        .collect();
    let children = instance.children().to_vec();
    let copy = world.create(class).ok()?;
    let _ = world.set_name(copy, name);
    for (name, value) in properties {
        let _ = world.set_property(copy, &name, value);
    }
    for child in children {
        if let Some(child) = copy_tree(world, child) {
            let _ = world.set_parent(child, Some(copy));
        }
    }
    Some(copy)
}

#[cfg(test)]
#[path = "paint_frame_tests.rs"]
mod tests;
