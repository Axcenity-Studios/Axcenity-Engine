//! Sketches on a floor plan before it's baked (`docs/editor/sketches.md`,
//! On floor plans). A Sketch drawn on a wall or a floor goes inside the
//! PlanWall or PlanRoom (or other plan item) it was drawn on, which keeps
//! it when it makes its pieces again, as it keeps its paint
//! (`core::spline::kept_in_generator`). Two things tie it to its item:
//!
//! - It follows it ([`Follow`]): when the wall (or its plan) moves, turns
//!   or gets longer, the sketch keeps its place on the wall, measured from
//!   the wall's Start along it. A sketch moved by hand stays where it was
//!   put, and that is its new place on the wall.
//! - Its cuts cut it ([`cut`]): each Cut Extrude and SketchHole in a
//!   sketch kept by an item takes its shape out of the pieces that item
//!   makes, every time they're made. A cut piece keeps its name, material
//!   and colour, drawn with a model of its own that collides as its
//!   precise shape; a piece the cuts take all of is left out.
//!
//! Its NewBody Extrudes, Sweeps, Revolves and Lofts make their solids as
//! any sketch's do, so a solid pulled out of a wall moves with the wall.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use axcenity_mesh_edit::Mesh;
use axcenity_mesh_edit::profile::{self, Body};
use glam::{Quat, Vec3};

use crate::building::{Block, Look, Swept};
use crate::floor_plan::{Plan, plan_of};
use crate::{NEXT_MODEL, orientation_from_rotation, rotation_from_orientation, vector3};

/// The texture tile a cut piece's faces are laid out over, in units: a
/// Part's own `TileSize` (8), so a cut wall looks like the rest.
const TILE: f64 = 8.0;

/// The Sketches `item` keeps (drawn on it), in order.
pub fn sketches_on(world: &World, item: InstanceId) -> Vec<InstanceId> {
    world.get(item).map_or_else(Vec::new, |instance| {
        instance
            .children()
            .iter()
            .copied()
            .filter(|&id| {
                world
                    .get(id)
                    .is_some_and(|c| c.class() == ClassName::Sketch)
            })
            .collect()
    })
}

/// The floor plan item (a PlanWall, PlanRoom, …) the Sketch `sketch` is
/// drawn on, if it's in one.
pub fn host_of(world: &World, sketch: InstanceId) -> Option<InstanceId> {
    let parent = world.get(sketch)?.parent()?;
    let class = world.get(parent)?.class();
    (crate::is_plan_item(class) && plan_of(world, parent).is_some()).then_some(parent)
}

/// The floor plan item (a PlanWall, PlanRoom, …) that made the piece
/// `part`, or that `part` is, or whose sketch made it (a solid pulled out
/// of a wall), if any: what a sketch drawn on it goes in.
pub fn item_of(world: &World, part: InstanceId) -> Option<InstanceId> {
    let maker = axcenity_core::spline::generator_of(world, part).unwrap_or(part);
    let class = world.get(maker)?.class();
    if crate::is_plan_item(class) {
        return plan_of(world, maker).map(|_| maker);
    }
    let sketch = world.get(maker)?.parent()?;
    (world.get(sketch)?.class() == ClassName::Sketch)
        .then(|| host_of(world, sketch))
        .flatten()
}

/// The frame a sketch on `item` keeps its place in: for a wall, its Start
/// at the plan's floor, X along the wall and Y up; for anything else in a
/// plan, the plan's own (its origin and turn). `None` when `item` isn't in
/// a plan or its wall isn't in the plan's walls.
pub fn host_frame(world: &World, item: InstanceId) -> Option<(Vec3, Quat)> {
    let plan = Plan::of(world, plan_of(world, item)?)?;
    host_frame_in(world, &plan, item)
}

fn host_frame_in(world: &World, plan: &Plan, item: InstanceId) -> Option<(Vec3, Quat)> {
    let turn = rotation_from_orientation(Vec3::new(0.0, plan.settings.turn, 0.0));
    if world.get(item)?.class() != ClassName::PlanWall {
        return Some((plan.to_world(glam::Vec2::ZERO, 0.0), turn));
    }
    let wall = &plan.walls[plan.wall_index(item)?];
    let along = wall.direction();
    // Turned round Y so its X runs from Start to End (plan X, Z).
    let yaw = (-along.y).atan2(along.x);
    Some((
        plan.to_world(wall.start, 0.0),
        turn * Quat::from_rotation_y(yaw),
    ))
}

/// Where a sketch was last seen, and the frame of what it's drawn on then.
#[derive(Clone, PartialEq)]
struct Seen {
    host: InstanceId,
    frame: (Vec3, Quat),
    position: Option<Value>,
    orientation: Option<Value>,
}

/// Keeps each sketch drawn on a floor plan item where it is on the item
/// (see the module's notes). One per world, in `Generators`.
#[derive(Default)]
pub struct Follow {
    seen: HashMap<InstanceId, Seen>,
}

impl Follow {
    /// Moves each sketch on a plan item whose item moved since the last
    /// call, by as much as the item moved, unless the sketch was moved
    /// too (by hand, by undo, or by a file loading): then where it is now
    /// is where it is on the item. The first call only looks.
    pub fn update(&mut self, world: &mut World) {
        let sketches: Vec<(InstanceId, InstanceId)> = world
            .all_of(ClassName::Sketch)
            .filter_map(|sketch| Some((sketch, host_of(world, sketch)?)))
            .collect();
        self.seen
            .retain(|id, _| sketches.iter().any(|(sketch, _)| sketch == id));
        let mut plans: HashMap<InstanceId, Option<Plan>> = HashMap::new();
        for (sketch, host) in sketches {
            let Some(plan_id) = plan_of(world, host) else {
                continue;
            };
            let plan = plans
                .entry(plan_id)
                .or_insert_with(|| Plan::of(world, plan_id));
            let Some(frame) = plan
                .as_ref()
                .and_then(|plan| host_frame_in(world, plan, host))
            else {
                self.seen.remove(&sketch);
                continue;
            };
            let Some(instance) = world.get(sketch) else {
                continue;
            };
            let position = instance.property("Position").cloned();
            let orientation = instance.property("Orientation").cloned();
            let now = Seen {
                host,
                frame,
                position,
                orientation,
            };
            let Some(was) = self.seen.get(&sketch) else {
                self.seen.insert(sketch, now);
                continue;
            };
            let unmoved = was.host == host
                && was.position == now.position
                && was.orientation == now.orientation;
            if !unmoved || was.frame == frame {
                self.seen.insert(sketch, now);
                continue;
            }
            // Its item moved: the same place on it, from the new frame.
            let (origin, turn) = crate::sketch::frame(world, sketch);
            let (old_origin, old_turn) = was.frame;
            let local = old_turn.inverse() * (origin - old_origin);
            let local_turn = old_turn.inverse() * turn;
            let (new_origin, new_turn) = frame;
            let origin = new_origin + new_turn * local;
            let turned = new_turn * local_turn;
            let position = Value::Vector3(vector3(origin));
            let orientation = Value::Vector3(orientation_from_rotation(turned));
            let _ = world.set_property(sketch, "Position", position.clone());
            let _ = world.set_property(sketch, "Orientation", orientation.clone());
            carry_paths(world, sketch, was.frame, frame);
            self.seen.insert(
                sketch,
                Seen {
                    host,
                    frame,
                    position: Some(position),
                    orientation: Some(orientation),
                },
            );
        }
    }
}

/// Carries the points of every Spline in `sketch` (a Sweep's path round a
/// face, Sweep Around) from the frame `from` to `to`, keeping their place
/// in it.
fn carry_paths(world: &mut World, sketch: InstanceId, from: (Vec3, Quat), to: (Vec3, Quat)) {
    let points: Vec<InstanceId> = world
        .all_below(sketch, |class| class == ClassName::Spline)
        .into_iter()
        .flat_map(|spline| world.get(spline).map(|s| s.children().to_vec()))
        .flatten()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|p| p.class() == ClassName::SplinePoint)
        })
        .collect();
    let turn = to.1 * from.1.inverse();
    for point in points {
        let Some(instance) = world.get(point) else {
            continue;
        };
        let at = instance
            .property("Position")
            .and_then(Value::as_vector3)
            .map(crate::v3);
        let handles: Vec<(&str, Vec3)> = ["InTangent", "OutTangent"]
            .into_iter()
            .filter_map(|name| Some((name, crate::v3(instance.property(name)?.as_vector3()?))))
            .collect();
        if let Some(at) = at {
            let moved = to.0 + turn * (at - from.0);
            let _ = world.set_property(point, "Position", Value::Vector3(vector3(moved)));
        }
        for (name, handle) in handles {
            let _ = world.set_property(point, name, Value::Vector3(vector3(turn * handle)));
        }
    }
}

/// Feeds what the cuts on `item` cut with into `hasher`: each kept
/// sketch's place, shapes, Cut Extrudes and SketchHoles, so its pieces are
/// made again when one changes.
pub(crate) fn inputs(world: &World, item: InstanceId, hasher: &mut DefaultHasher) {
    for sketch in sketches_on(world, item) {
        sketch.hash(hasher);
        crate::sketch::feed_cuts(world, sketch, hasher);
    }
}

/// The cutting tools of every sketch `item` keeps, in the world.
pub fn tools_on(world: &World, item: InstanceId) -> Vec<Mesh> {
    sketches_on(world, item)
        .into_iter()
        .flat_map(|sketch| crate::sketch::tools_of(world, sketch))
        .collect()
}

/// What [`cut`] did to an item's pieces.
#[derive(Default)]
pub(crate) struct Cuts {
    /// The models it made for the cut pieces, and their pieces' looks.
    made: Vec<CutPiece>,
    /// What went wrong.
    pub problem: Option<String>,
}

struct CutPiece {
    model: String,
    variant: Option<String>,
    material: axcenity_core::Material,
    color: axcenity_core::Color3,
}

impl Cuts {
    /// The runtime models made, to forget when the item is made again.
    pub fn models(&self) -> Vec<String> {
        self.made.iter().map(|piece| piece.model.clone()).collect()
    }
}

/// Takes the cuts of the sketches `item` keeps out of `blocks` (placed in
/// the world): each block a tool reaches becomes a model of its cut shape
/// (see the module's notes). A built-in model (a fitting, a trim) isn't cut.
pub(crate) fn cut(
    world: &World,
    assets: &Assets,
    item: InstanceId,
    blocks: &mut Vec<Block>,
) -> Cuts {
    let mut cuts = Cuts::default();
    let tools = tools_on(world, item);
    if tools.is_empty() {
        return cuts;
    }
    let reach: Vec<(Vec3, Vec3)> = tools.iter().map(Mesh::bounds).collect();
    let mut reached_any = false;
    let mut kept = Vec::with_capacity(blocks.len());
    for mut block in blocks.drain(..) {
        let Some((body, material, color, variant)) = body_of(&block) else {
            kept.push(block);
            continue;
        };
        let near: Vec<Mesh> = tools
            .iter()
            .zip(&reach)
            .filter(|(_, r)| profile::boxes_meet(box_of(&block), **r))
            .map(|(tool, _)| tool.clone())
            .collect();
        if near.is_empty() {
            kept.push(block);
            continue;
        }
        // Laid out in the block's turn from the world's origin, so the
        // textures of pieces turned alike (a wall's) line up across them.
        let shift = block.rotation.inverse() * block.center;
        let body = moved(&body, shift);
        let cut = match profile::cut(&body, Vec3::ZERO, block.rotation, &near, TILE) {
            Ok(Some(cut)) => cut,
            Ok(None) => {
                kept.push(block);
                continue;
            }
            // Cut away whole: nothing of it is left to make.
            Err(_) => {
                reached_any = true;
                continue;
            }
        };
        reached_any = true;
        let Some((cut, middle, size)) = centred(cut) else {
            continue;
        };
        // A cut pane of glass stays as see-through as it was.
        let transparency = match &block.look {
            Look::Part { transparency, .. } => *transparency,
            Look::Swept(swept) => swept.transparency,
            _ => 0.0,
        };
        let swept = Swept {
            body: cut,
            path: Vec::new(),
            closed: false,
            material,
            color,
            variant: variant.clone(),
            transparency,
            wire: None,
            dull: false,
        };
        match crate::swept_model(&swept, true) {
            Ok(model) => {
                let id = format!(
                    ":runtime/plancut{}.glb",
                    NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                );
                assets.insert(&id, model);
                block.center = block.rotation * middle;
                block.size = size;
                block.look = Look::Model(id.clone());
                cuts.made.push(CutPiece {
                    model: id,
                    variant,
                    material,
                    color,
                });
                kept.push(block);
            }
            Err(why) => {
                cuts.problem = Some(format!("A cut floor plan {} {why}.", block.name));
                kept.push(block);
            }
        }
    }
    *blocks = kept;
    if !reached_any {
        let name = world.get(item).map_or("", |i| i.name());
        cuts.problem = Some(format!(
            "A sketch on {name} has a cut that doesn't reach it: move the sketch onto it, or \
             take it out of {name} in the Explorer."
        ));
    }
    cuts
}

/// Gives each cut piece among `results` (`cut`'s) its material file and
/// tint, and has it collide as its precise shape, holes open.
pub(crate) fn finish(world: &mut World, results: &[InstanceId], cuts: &Cuts) {
    if cuts.made.is_empty() {
        return;
    }
    for &id in results {
        let Some(Value::String(mesh)) = world.get(id).and_then(|p| p.property("MeshId")).cloned()
        else {
            continue;
        };
        let Some(piece) = cuts.made.iter().find(|piece| piece.model == mesh) else {
            continue;
        };
        let _ = world.set_property(
            id,
            "CollisionFidelity",
            Value::EnumItem(EnumItem {
                enum_name: "CollisionFidelity".to_owned(),
                item: "PreciseConvexDecomposition".to_owned(),
            }),
        );
        if let Some(variant) = &piece.variant {
            let _ = world.set_property(id, "MaterialVariant", Value::String(variant.clone()));
        }
        let tint =
            axcenity_core::material_value_attribute(&piece.material.model_material_name(), "tint");
        let _ = world.set_attribute(id, &tint, Some(Value::Color3(piece.color)));
    }
}

/// A block's solid round its centre, in its own turn, and its look, if
/// it's one a cut can take shape out of.
#[allow(clippy::type_complexity)]
fn body_of(
    block: &Block,
) -> Option<(
    Body,
    axcenity_core::Material,
    axcenity_core::Color3,
    Option<String>,
)> {
    match &block.look {
        Look::Part {
            wedge,
            material,
            color,
            variant,
            ..
        } => Some((
            box_body(block.size, *wedge),
            *material,
            *color,
            variant.clone(),
        )),
        Look::Swept(swept) => Some((
            swept.body.clone(),
            swept.material,
            swept.color,
            swept.variant.clone(),
        )),
        Look::Model(_) => None,
    }
}

/// The world box sure to hold `block`.
fn box_of(block: &Block) -> (Vec3, Vec3) {
    let half = block.size / 2.0;
    let reach = (block.rotation * Vec3::X * half.x).abs()
        + (block.rotation * Vec3::Y * half.y).abs()
        + (block.rotation * Vec3::Z * half.z).abs();
    (block.center - reach, block.center + reach)
}

/// `body` with every corner moved by `by`.
fn moved(body: &Body, by: Vec3) -> Body {
    let mut out = body.clone();
    for p in &mut out.positions {
        *p = (Vec3::from(*p) + by).to_array();
    }
    for piece in &mut out.pieces {
        for p in piece {
            *p = (Vec3::from(*p) + by).to_array();
        }
    }
    out
}

/// `body` moved so its box is round its centre: it, the middle it was
/// round, and its size. `None` when it has no corners.
fn centred(body: Body) -> Option<(Body, Vec3, Vec3)> {
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(low, high), &p| (low.min(Vec3::from(p)), high.max(Vec3::from(p))),
    );
    if !low.is_finite() || !high.is_finite() {
        return None;
    }
    let middle = (low + high) / 2.0;
    Some((
        moved(&body, -middle),
        middle,
        (high - low).max(Vec3::splat(1e-3)),
    ))
}

/// A block (or, `wedge`, a wedge: its slope rising from the front, -Z, to
/// the top of its back, +Z) of `size` round its centre, as a closed
/// solid. Its uvs are left for the cut to lay out.
fn box_body(size: Vec3, wedge: bool) -> Body {
    let h = size / 2.0;
    let corner = |x: f32, y: f32, z: f32| Vec3::new(x * h.x, y * h.y, z * h.z);
    let mut faces: Vec<Vec<Vec3>> = Vec::new();
    if wedge {
        let (fbl, fbr) = (corner(-1.0, -1.0, -1.0), corner(1.0, -1.0, -1.0));
        let (bbl, bbr) = (corner(-1.0, -1.0, 1.0), corner(1.0, -1.0, 1.0));
        let (btl, btr) = (corner(-1.0, 1.0, 1.0), corner(1.0, 1.0, 1.0));
        faces.push(vec![fbl, fbr, bbr, bbl]); // bottom
        faces.push(vec![bbl, bbr, btr, btl]); // back
        faces.push(vec![fbl, btl, btr, fbr]); // slope
        faces.push(vec![fbr, btr, bbr]); // right
        faces.push(vec![fbl, bbl, btl]); // left
    } else {
        let c = |i: usize| {
            corner(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            )
        };
        // Each face's corners anticlockwise seen from outside.
        for quad in [
            [0, 1, 5, 4], // bottom (-Y)
            [2, 6, 7, 3], // top (+Y)
            [0, 4, 6, 2], // left (-X)
            [1, 3, 7, 5], // right (+X)
            [0, 2, 3, 1], // front (-Z)
            [4, 5, 7, 6], // back (+Z)
        ] {
            faces.push(quad.iter().map(|&i| c(i)).collect());
        }
    }
    let mut body = Body::default();
    let mut corners: Vec<[f32; 3]> = Vec::new();
    for face in faces {
        let normal = (face[1] - face[0])
            .cross(face[2] - face[0])
            .normalize_or_zero();
        let first = body.positions.len() as u32;
        for &p in &face {
            body.positions.push(p.to_array());
            body.normals.push(normal.to_array());
            body.uvs.push([0.0, 0.0]);
            if !corners.contains(&p.to_array()) {
                corners.push(p.to_array());
            }
        }
        for k in 1..face.len() as u32 - 1 {
            body.indices.extend([first, first + k, first + k + 1]);
        }
    }
    body.pieces = vec![corners];
    body
}
