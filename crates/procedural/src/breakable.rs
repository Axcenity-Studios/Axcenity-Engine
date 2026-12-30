//! Breakable floor plans (weathering stage 3): with a FloorPlan's
//! `Breakable` on, the glass it makes shatters, its doors' leaves come off
//! their hinges and its railings break when hit hard enough in Play.
//!
//! Each such piece gets a Fracture as Make Breakable would give a part of
//! its Material (`core::breakable`), but every one shatters: a door leaf in
//! one piece (it falls off whole) and all of a door's leaf pieces together
//! (`BreaksWith`), glass and wood in a few. The pieces are cut here, in
//! memory (`mesh_edit::pieces_of_part`, or `pieces_of_mesh_part` for a
//! swept handrail, `Assets::insert_model_file`), under
//! a name made from what they're cut from, so every device cuts the same
//! file under the same name and panes alike share one. A piece that breaks
//! is noted on what made it (`core::breakable::BROKEN_PIECES`), which is
//! sent to every device, so it isn't made again (`left_out`), though its
//! pieces are still cut, for devices that join after it broke. An aged
//! Weathering over the plan weakens its wood.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use axcenity_assets::Assets;
use axcenity_core::breakable::{self as core_breakable, BREAKS_WITH, PIECE_KEY};
use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, World};

use glam::Vec3;

use crate::building::{Block, Look};

/// What a piece of a floor plan is, by the name it's made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Glass,
    /// Part of a door's leaf: its stiles and rails, panels, handle,
    /// hinges and astragal.
    Leaf,
    Railing,
}

impl Kind {
    pub(crate) fn of(name: &str) -> Option<Kind> {
        match name {
            "Glass" => Some(Kind::Glass),
            "Leaf" | "Panel" | "Handle" | "Hinge" | "Astragal" | "Deadbolt" | "Kickplate" => {
                Some(Kind::Leaf)
            }
            "Handrail" | "BottomRail" | "MidRail" | "Cable" | "RailSupport" | "Baluster"
            | "Post" => Some(Kind::Railing),
            // A fence's pieces break as a railing's do.
            "FencePost" | "GatePost" | "FenceRail" | "FenceBoard" | "Picket" | "MetalPicket"
            | "Gate" => Some(Kind::Railing),
            _ => None,
        }
    }
}

/// How much an Age of 1 takes off wood's Threshold: rotten railings and
/// doors give way to a running push.
const AGED_WOOD: f64 = 0.5;
/// The fewest and most pieces a railing's wood breaks into.
const RAILING_PIECES: (f64, f64) = (2.0, 6.0);

/// Each block's key among what its generator makes: its name and how many
/// blocks before it have that name (`Glass#2`).
pub(crate) fn keys(blocks: &[Block]) -> Vec<String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    blocks
        .iter()
        .map(|block| {
            let count = seen.entry(block.name).or_default();
            let key = format!("{}#{count}", block.name);
            *count += 1;
            key
        })
        .collect()
}

/// Takes out of `results` (made from blocks with `keys`, in order) the
/// parts `item` has noted broke, and those keyed in `fallen` (railing
/// guards whose handrail broke, [`fallen_guards`]), and returns the rest.
/// They're made and marked first, so their pieces are cut on this device
/// too: a player who joins after a pane broke loads its pieces from that
/// cut.
pub(crate) fn left_out(
    world: &mut World,
    item: InstanceId,
    results: Vec<InstanceId>,
    keys: &[String],
    fallen: &[String],
) -> Vec<InstanceId> {
    let mut broken = world
        .get(item)
        .map(core_breakable::broken_pieces)
        .unwrap_or_default();
    broken.extend_from_slice(fallen);
    if broken.is_empty() || results.len() != keys.len() {
        return results;
    }
    results
        .into_iter()
        .zip(keys)
        .filter_map(|(part, key)| {
            if broken.contains(key) {
                let _ = world.destroy(part);
                None
            } else {
                Some(part)
            }
        })
        .collect()
}

/// Units from a railing guard's top middle within which a handrail runs
/// over it: the guard's top is the handrail's line.
const GUARD_UNDER: f32 = 0.15;

/// The keys (as [`keys`] makes them for `blocks`) of the unseen guards
/// under railings' handrails (`RailGuard`, `BalconyGuard`) whose handrail
/// `item` has noted broke: with the rail gone a character may go through
/// there, while a guard whose handrail stands stops one, though a
/// baluster under it broke. A guard's top middle is on its stretch of
/// handrail, which a handrail piece (straight, maybe over several
/// stretches) passes within [`GUARD_UNDER`] of.
pub(crate) fn fallen_guards(world: &World, item: InstanceId, blocks: &[Block]) -> Vec<String> {
    let broken = world
        .get(item)
        .map(core_breakable::broken_pieces)
        .unwrap_or_default();
    if broken.is_empty() {
        return Vec::new();
    }
    let keys = keys(blocks);
    let rails: Vec<&Block> = blocks
        .iter()
        .zip(&keys)
        .filter(|(block, key)| block.name == "Handrail" && broken.contains(key))
        .map(|(block, _)| block)
        .collect();
    blocks
        .iter()
        .zip(keys)
        .filter(|(block, _)| is_guard(block.name))
        .filter(|(guard, _)| {
            let top = guard.center + Vec3::Y * guard.size.y / 2.0;
            rails.iter().any(|rail| runs_by(rail, top, GUARD_UNDER))
        })
        .map(|(_, key)| key)
        .collect()
}

/// Whether a part named `name` is an unseen guard under a handrail.
pub(crate) fn is_guard(name: &str) -> bool {
    matches!(name, "RailGuard" | "BalconyGuard")
}

/// Whether `block` passes within `reach` of `point`: a swept solid's path,
/// or else its box.
fn runs_by(block: &Block, point: Vec3, reach: f32) -> bool {
    match &block.look {
        Look::Swept(swept) => {
            let at: Vec<Vec3> = swept
                .path
                .iter()
                .map(|&p| block.center + block.rotation * p)
                .collect();
            let closing = swept.closed.then(|| (at[at.len() - 1], at[0]));
            at.windows(2)
                .map(|pair| (pair[0], pair[1]))
                .chain(closing)
                .any(|(a, b)| to_segment(point, a, b) <= reach)
        }
        _ => {
            let local = block.rotation.inverse() * (point - block.center);
            (local.abs() - block.size / 2.0).max_element() <= reach
        }
    }
}

/// How far `point` is from the segment from `a` to `b`.
fn to_segment(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    let t = (point - a).dot(along) / along.length_squared().max(f32::EPSILON);
    point.distance(a + along * t.clamp(0.0, 1.0))
}

/// Whether `plan`'s `Breakable` is on.
pub(crate) fn on(world: &World, plan: InstanceId) -> bool {
    world
        .get(plan)
        .and_then(|plan| plan.property("Breakable"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Gives the breakable pieces among `results` (made from blocks with
/// `keys`, in order) their Fractures, if `plan`'s `Breakable` is on.
pub(crate) fn mark(
    world: &mut World,
    assets: &Assets,
    plan: InstanceId,
    results: &[InstanceId],
    keys: &[String],
) {
    if !on(world, plan) || results.len() != keys.len() {
        return;
    }
    let age = axcenity_core::weathering::governing(world, plan)
        .and_then(|id| world.get(id))
        .map(axcenity_core::weathering::Weathering::read)
        .filter(|weathering| weathering.enabled)
        .map_or(0.0, |weathering| weathering.age);
    // A door's leaves are made one after another, each its `Leaf` parts
    // (stiles and rails) first, so a `Leaf` after the rest of a leaf
    // starts the next one, which breaks off on its own.
    let mut leaf = 0;
    let mut in_leaf_rest = false;
    for (&part, key) in results.iter().zip(keys) {
        let Some(instance) = world.get(part) else {
            continue;
        };
        let Some(kind) = Kind::of(instance.name()) else {
            continue;
        };
        // Blocks are Parts; swept pieces (handrails) MeshParts.
        if !matches!(instance.class(), ClassName::Part | ClassName::MeshPart) {
            continue;
        }
        let group = (kind == Kind::Leaf).then(|| {
            let frame = instance.name() == "Leaf";
            if frame && in_leaf_rest {
                leaf += 1;
            }
            in_leaf_rest = !frame;
            format!("Leaf{leaf}")
        });
        let _ = world.set_attribute(part, PIECE_KEY, Some(Value::String(key.clone())));
        add_fracture(world, assets, part, kind, group, age);
    }
}

/// A Fracture in `part` for a piece of `kind`, `age` (0 to 1) old, with its
/// pieces cut; a door leaf's parts share `group`, so they break together.
fn add_fracture(
    world: &mut World,
    assets: &Assets,
    part: InstanceId,
    kind: Kind,
    group: Option<String>,
    age: f64,
) {
    let Some(instance) = world.get(part) else {
        return;
    };
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    let size = instance
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap_or_default();
    let shape = instance.property("Shape").and_then(Value::as_part_type);
    let mut properties = core_breakable::properties(material, size, shape, 0);
    let wood = matches!(material, Material::Wood | Material::WoodPlanks);
    let set = |properties: &mut Vec<(&'static str, Value)>, name: &str, value: Value| {
        if let Some(entry) = properties.iter_mut().find(|(key, _)| *key == name) {
            entry.1 = value;
        }
    };
    // Every one shatters: the plan's pieces have no connections.
    set(
        &mut properties,
        "DamageMode",
        Value::EnumItem(EnumItem {
            enum_name: "FractureDamageMode".to_owned(),
            item: "Shatter".to_owned(),
        }),
    );
    set(&mut properties, "LoadStrength", Value::Number(0.0));
    match kind {
        Kind::Glass => {}
        Kind::Leaf => set(&mut properties, "Pieces", Value::Number(1.0)),
        Kind::Railing => {
            let pieces = properties
                .iter()
                .find(|(key, _)| *key == "Pieces")
                .and_then(|(_, value)| value.as_number())
                .unwrap_or(RAILING_PIECES.0)
                .clamp(RAILING_PIECES.0, RAILING_PIECES.1);
            set(&mut properties, "Pieces", Value::Number(pieces));
        }
    }
    if wood && kind != Kind::Glass {
        let threshold = properties
            .iter()
            .find(|(key, _)| *key == "Threshold")
            .and_then(|(_, value)| value.as_number())
            .unwrap_or(45.0);
        let weaker = threshold * (1.0 - AGED_WOOD * age.clamp(0.0, 1.0));
        set(&mut properties, "Threshold", Value::Number(weaker));
    }
    let Ok(fracture) = world.create(ClassName::Fracture) else {
        return;
    };
    for (name, value) in properties {
        let _ = world.set_property(fracture, name, value);
    }
    if let Some(group) = group {
        let _ = world.set_attribute(fracture, BREAKS_WITH, Some(Value::String(group)));
    }
    if world.set_parent(fracture, Some(part)).is_err() {
        let _ = world.destroy(fracture);
        return;
    }
    if let Some(path) = cut(world, assets, part, fracture) {
        let _ = world.set_property(fracture, "PiecesId", Value::String(path));
    }
}

/// The name `part`'s pieces are kept under, made from everything they're
/// cut from (its shape, size and look, and the Fracture's cutting), so
/// every device names the same pieces alike, and cuts them (once) if
/// they aren't kept yet.
fn cut(world: &World, assets: &Assets, part: InstanceId, fracture: InstanceId) -> Option<String> {
    let instance = world.get(part)?;
    let settings = axcenity_mesh_edit::Settings::of(world.get(fracture)?);
    let mut hasher = DefaultHasher::new();
    for name in [
        "Shape",
        "Material",
        "Color",
        "Transparency",
        "Metalness",
        "Roughness",
        "TileSize",
    ] {
        if let Some(value) = instance.property(name) {
            format!("{name}={value:?}").hash(&mut hasher);
        }
    }
    // Sizes to a thousandth, as two devices may differ in the last bits.
    let thousandths = |side: f32| (side * 1000.0).round() as i64;
    if let Some(size) = instance.property("Size").and_then(Value::as_vector3) {
        for side in [size.x, size.y, size.z] {
            thousandths(side).hash(&mut hasher);
        }
    }
    // A swept piece's model is named by a count that differs between
    // devices, so its shape is hashed instead.
    let mesh_part = instance.class() == ClassName::MeshPart;
    if mesh_part {
        let mesh_id = instance.property("MeshId").and_then(Value::as_str)?;
        let model = assets.model_blocking(mesh_id)?;
        for primitive in &model.primitives {
            for corner in &primitive.positions {
                corner.map(thousandths).hash(&mut hasher);
            }
            primitive.indices.hash(&mut hasher);
            format!("{:?}", primitive.material.base_color).hash(&mut hasher);
        }
    }
    format!(
        "{}:{}:{:?}:{:?}",
        settings.pieces, settings.seed, settings.pattern, settings.interior
    )
    .hash(&mut hasher);
    let path = format!(":runtime/breakable-{:016x}.glb", hasher.finish());
    if !assets.has_model_file(&path) {
        let bytes = if mesh_part {
            axcenity_mesh_edit::pieces_of_mesh_part(instance, assets, &settings)
        } else {
            axcenity_mesh_edit::pieces_of_part(instance, &settings)
        }
        .ok()?;
        assets.insert_model_file(&path, bytes).ok()?;
    }
    Some(path)
}
