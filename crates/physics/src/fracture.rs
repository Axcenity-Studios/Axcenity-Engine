//! Fractures (Phase 42): a part with a generated Fracture in it is
//! replaced by its pieces when something hits it faster than the
//! Fracture's `Threshold`, or when a script calls `Shatter(point, force)`.
//!
//! The pieces are the objects `Piece1`, `Piece2`, … of the Fracture's
//! `PiecesId` file (made by `mesh_edit`), in the part's own space: the
//! whole file is the part's shape, so it's stretched to the part's `Size`
//! the way a MeshPart's model is. Each piece becomes a MeshPart where it
//! was in the part, in a Model named after the part, moving as the part
//! did and flying away from the point. The part leaves the game (its
//! parent becomes nil), keeping its Fracture, so `Shattered` can fire on it.
//!
//! After `DebrisLifetime` seconds the pieces are gone: they fade out over
//! the last second (or the whole time, if it's shorter) and their Model is
//! destroyed.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::{
    Assets, FractureGraph, Model, ModelFormat, fracture_graph_path, list_objects,
};
use axcenity_core::{ClassName, Instance, InstanceId, PartType, Value, Vector3, World};
use rapier3d::glamx::Vec3;

use crate::shapes::{Fidelity, Form, collider};
use crate::{Body, Mass, finite, orientation_to_quat, to_vec3, to_vector3};

/// The attributes each piece keeps of its part's `Material` (its name) and
/// `Color`.
pub const BROKE_FROM_MATERIAL: &str = "BrokeFromMaterial";
pub const BROKE_FROM_COLOR: &str = "BrokeFromColor";

/// How long the pieces take to fade out at the end of their lifetime.
pub(crate) const FADE_SECONDS: f64 = 1.0;

/// A part that shatters when hit hard enough, read at every sync.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Breakable {
    pub(crate) fracture: InstanceId,
    /// Its `DamageMode` is Progressive (AP3b): hits damage it.
    pub(crate) progressive: bool,
    /// Units a second. Impacts never shatter one whose `Threshold` isn't
    /// above 0; only `Shatter` does.
    pub(crate) threshold: f32,
}

/// The parts in `parts` with a generated Fracture in them, by part.
pub(crate) fn breakables(
    world: &World,
    parts: &BTreeMap<InstanceId, Body>,
) -> BTreeMap<InstanceId, Breakable> {
    // From the Fractures, which are few, rather than from every part.
    let parents = world
        .all_of(ClassName::Fracture)
        .filter_map(|fracture| world.get(fracture)?.parent())
        .filter(|part| parts.contains_key(part));
    parents
        .filter_map(|part| {
            let fracture = fracture_in(world, part)?;
            let instance = world.get(fracture)?;
            let threshold = threshold_of(instance);
            Some((
                part,
                Breakable {
                    fracture,
                    progressive: crate::progressive::is_progressive(instance),
                    threshold,
                },
            ))
        })
        .collect()
}

/// A Fracture's `Threshold`, infinite for one that isn't above 0.
pub(crate) fn threshold_of(fracture: &Instance) -> f32 {
    let threshold = fracture
        .property("Threshold")
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32;
    if threshold > 0.0 {
        threshold
    } else {
        f32::INFINITY
    }
}

/// The first Fracture directly in `part` whose pieces have been generated.
fn fracture_in(world: &World, part: InstanceId) -> Option<InstanceId> {
    world.get(part)?.children().iter().copied().find(|&child| {
        world.get(child).is_some_and(|fracture| {
            fracture.class() == ClassName::Fracture && !pieces_id(fracture).is_empty()
        })
    })
}

fn pieces_id(fracture: &Instance) -> &str {
    fracture
        .property("PiecesId")
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// What one shatter left: the Fracture it was, the Model holding the
/// pieces, and the pieces with how see-through each started.
pub(crate) struct Debris {
    pub(crate) fracture: InstanceId,
    /// The parts that broke into these pieces: the Fracture's, and those
    /// that broke with it (`BreaksWith`).
    pub(crate) broke: Vec<InstanceId>,
    model: InstanceId,
    pieces: Vec<(InstanceId, f64)>,
    /// Seconds since the shatter, and how long the pieces last (infinite
    /// for a `DebrisLifetime` of 0).
    age: f64,
    lifetime: f64,
}

impl Debris {
    /// The pieces, in order.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.pieces.iter().map(|&(id, _)| id)
    }
}

/// Where a Fracture's pieces go in its part, and what each takes from it.
pub(crate) struct Layout {
    pub(crate) part: InstanceId,
    file: String,
    parent: Option<InstanceId>,
    /// `<part>Pieces`, the Model the pieces go in.
    name: String,
    orientation: Vector3,
    /// The part's, at least 1e-3.
    pub(crate) mass: f32,
    copied: Vec<(&'static str, Value)>,
    /// What the part was made of and its colour, kept on each piece as
    /// attributes ([`BROKE_FROM_MATERIAL`], [`BROKE_FROM_COLOR`]): a
    /// MeshPart has no Material of its own, and the dust and chips the
    /// pieces throw up as they come loose go by them.
    broke_from: Vec<(&'static str, Value)>,
    physical: Option<axcenity_core::PhysicalProperties>,
    pub(crate) transparency: f64,
    /// Each piece's object, its middle in the world and its size.
    pub(crate) placed: Vec<(String, Vec3, Vec3)>,
    /// Each piece's middle in the part's own space: from the part's middle,
    /// before turning.
    pub(crate) local: Vec<Vec3>,
    /// How the part is turned.
    pub(crate) turn: rapier3d::glamx::Quat,
    /// Mass per cubic unit of its pieces.
    pub(crate) density: f32,
    /// From the file's units to the part's (before turning).
    pub(crate) scale: Vec3,
}

impl Layout {
    /// The layout of the Fracture `fracture`'s pieces in its part as it is
    /// now. `None` if the Fracture isn't in a part, its pieces haven't been
    /// generated or can't be loaded, or the part has broken numbers.
    pub(crate) fn of(
        world: &World,
        assets: &Assets,
        files: &mut PieceFiles,
        fracture: InstanceId,
    ) -> Option<Self> {
        let instance = world.get(fracture)?;
        if instance.class() != ClassName::Fracture {
            return None;
        }
        let file = pieces_id(instance).to_owned();
        let part_id = instance.parent()?;
        let part = world.get(part_id)?;
        if !part.class().is_base_part() {
            return None;
        }
        let vector = |name| part.property(name).and_then(Value::as_vector3);
        let (position, orientation, size) =
            (vector("Position")?, vector("Orientation")?, vector("Size")?);
        if ![position, orientation, size].iter().all(|v| finite(*v)) {
            return None;
        }
        let loaded = files.get(assets, &file)?;
        let (pieces, whole) = (&loaded.pieces, &loaded.whole);
        let mass = Mass::of(world, assets, part_id).map_or(1.0, |mass| mass.mass.max(1e-3));
        let copied: Vec<(&'static str, Value)> = [
            "Transparency",
            "CastShadow",
            "CanCollide",
            "CanTouch",
            "CanQuery",
            "CollisionGroup",
        ]
        .into_iter()
        .filter_map(|name| Some((name, part.property(name)?.clone())))
        .collect();
        let broke_from = [
            part.property("Material")
                .and_then(Value::as_material)
                .map(|material| (BROKE_FROM_MATERIAL, Value::String(material.as_str().into()))),
            part.property("Color")
                .and_then(Value::as_color3)
                .map(|color| (BROKE_FROM_COLOR, Value::Color3(color))),
        ]
        .into_iter()
        .flatten()
        .collect();
        // MeshParts weigh what Plastic does unless told otherwise, so pieces
        // of a Metal part keep their weight this way.
        let physical = part
            .property("CustomPhysicalProperties")
            .and_then(Value::as_physical_properties)
            .flatten()
            .or_else(|| {
                part.property("Material")
                    .and_then(Value::as_material)
                    .map(|material| material.physical())
            });
        // The file's units stretched to the part's shape, as for a
        // MeshPart's model.
        let stretch = Vec3::from(whole.size)
            .to_array()
            .map(|axis| if axis > 0.0 { axis } else { 1.0 });
        let shape = part.property("Shape").and_then(Value::as_part_type);
        let scale = shape_bounds(shape, to_vec3(size)) / Vec3::from(stretch);
        let middle = Vec3::from(whole.center);
        let turn = orientation_to_quat(orientation);
        let position = to_vec3(position);
        let local: Vec<Vec3> = pieces
            .iter()
            .map(|(_, model)| (Vec3::from(model.center) - middle) * scale)
            .collect();
        let placed = pieces
            .iter()
            .zip(&local)
            .map(|((object, model), local)| {
                let center = position + turn * *local;
                (object.clone(), center, Vec3::from(model.size) * scale)
            })
            .collect();
        let density = physical.map_or(
            axcenity_core::PhysicalProperties::CLASSIC.density,
            |physical| physical.density,
        );
        Some(Self {
            part: part_id,
            file,
            // What a generator made (a floor plan's pane) is made again
            // whenever its generator is, and is never saved or sent to
            // other devices: its pieces go beside the generator instead.
            parent: match axcenity_core::spline::generator_of(world, part_id) {
                Some(generator) => world.get(generator).and_then(Instance::parent),
                None => part.parent(),
            },
            name: format!("{}Pieces", part.name()),
            orientation,
            mass,
            copied,
            broke_from,
            physical,
            transparency: part
                .property("Transparency")
                .and_then(Value::as_number)
                .unwrap_or(0.0),
            placed,
            local,
            turn,
            density,
            scale,
        })
    }

    /// A Model named `<part>Pieces`, not yet in the game.
    pub(crate) fn model(&self, world: &mut World) -> Option<InstanceId> {
        let model = world.create(ClassName::Model).ok()?;
        let _ = world.set_name(model, self.name.clone());
        Some(model)
    }

    /// Makes each piece in `model`, moving at `velocity` (the part's) plus
    /// up to `force` ÷ the part's mass away from `point`: that much for the
    /// nearest pieces, half for the farthest. Adds them to `made`, with the
    /// transparency they start fading from.
    pub(crate) fn throw_pieces(
        &self,
        world: &mut World,
        model: InstanceId,
        point: Vector3,
        force: f32,
        velocity: Vector3,
        made: &mut Vec<(InstanceId, f64)>,
    ) {
        let farthest = self
            .placed
            .iter()
            .map(|(_, center, _)| center.distance(to_vec3(point)))
            .fold(0.0f32, f32::max)
            .max(1e-3);
        for index in 0..self.placed.len() {
            let center = self.placed[index].1;
            let away = (center - to_vec3(point)).normalize_or(Vec3::Y);
            let closeness = 1.0 - 0.5 * center.distance(to_vec3(point)) / farthest;
            let throw = to_vec3(velocity) + away * (force.max(0.0) / self.mass) * closeness;
            if let Some(piece) = self.make_piece(world, model, index, false, throw) {
                made.push((piece, self.transparency));
            }
        }
    }

    /// Puts `model` where the part was and takes the part out of the game.
    pub(crate) fn replace_part(&self, world: &mut World, model: InstanceId) {
        let _ = world.set_parent(model, self.parent);
        let _ = world.set_parent(self.part, None);
    }

    /// The piece `index` as a MeshPart in `model`, where it is in the part,
    /// anchored or moving at `velocity`.
    pub(crate) fn make_piece(
        &self,
        world: &mut World,
        model: InstanceId,
        index: usize,
        anchored: bool,
        velocity: Vec3,
    ) -> Option<InstanceId> {
        let (object, center, size) = self.placed.get(index)?;
        let piece = world.create(ClassName::MeshPart).ok()?;
        let _ = world.set_name(piece, object.clone());
        let mut properties = vec![
            ("MeshId", Value::String(format!("{}#{object}", self.file))),
            ("Size", Value::Vector3(to_vector3(*size))),
            ("Position", Value::Vector3(to_vector3(*center))),
            ("Orientation", Value::Vector3(self.orientation)),
            ("Anchored", Value::Bool(anchored)),
            (
                "AssemblyLinearVelocity",
                Value::Vector3(to_vector3(velocity)),
            ),
            (
                "CustomPhysicalProperties",
                Value::PhysicalProperties(self.physical),
            ),
        ];
        properties.extend(self.copied.iter().cloned());
        for (name, value) in properties {
            let _ = world.set_property(piece, name, value);
        }
        for (name, value) in &self.broke_from {
            let _ = world.set_attribute(piece, name, Some(value.clone()));
        }
        let _ = world.set_parent(piece, Some(model));
        Some(piece)
    }
}

/// Replaces the part the Fracture `fracture` is in with its pieces, which
/// move at `velocity` (the part's) plus up to `force` ÷ the part's mass
/// away from `point`: that much for the pieces nearest it, half for the
/// farthest. `None`, changing nothing, if the Fracture isn't in a part, its
/// pieces haven't been generated or can't be loaded, or the part has
/// broken numbers.
pub(crate) fn shatter(
    world: &mut World,
    assets: &Assets,
    files: &mut PieceFiles,
    fracture: InstanceId,
    point: Vector3,
    force: f32,
    velocity: Vector3,
) -> Option<Debris> {
    if !finite(point) || !finite(velocity) {
        return None;
    }
    let lifetime = debris_lifetime(world, fracture);
    let layout = Layout::of(world, assets, files, fracture)?;
    // A part breaks with the others beside it (in its generator or
    // Model) whose Fractures say the same `BreaksWith` (a door leaf's
    // pieces), and a generator remembers they broke, so it doesn't make
    // them again.
    let group: Vec<Layout> = breaks_with(world, fracture)
        .into_iter()
        .filter_map(|other| Layout::of(world, assets, files, other))
        .collect();
    let generated: Vec<InstanceId> = std::iter::once(layout.part)
        .chain(group.iter().map(|other| other.part))
        .collect();
    axcenity_core::breakable::note_broken_all(world, &generated);

    let model = layout.model(world)?;
    let mut made = Vec::new();
    for layout in std::iter::once(&layout).chain(&group) {
        layout.throw_pieces(world, model, point, force, velocity, &mut made);
    }
    layout.replace_part(world, model);
    for other in &group {
        let _ = world.set_parent(other.part, None);
    }
    Some(Debris {
        fracture,
        broke: generated,
        model,
        pieces: made,
        age: 0.0,
        lifetime,
    })
}

/// The Fractures of the other parts beside `fracture`'s part (in its
/// generator or Model) whose `BreaksWith` is the same as `fracture`'s, if
/// it has one.
fn breaks_with(world: &World, fracture: InstanceId) -> Vec<InstanceId> {
    let group_of =
        |fracture: &Instance| match fracture.attribute(axcenity_core::breakable::BREAKS_WITH) {
            Some(Value::String(group)) if !group.is_empty() => Some(group.clone()),
            _ => None,
        };
    let Some(instance) = world.get(fracture) else {
        return Vec::new();
    };
    let Some(group) = group_of(instance) else {
        return Vec::new();
    };
    let Some(part) = instance.parent() else {
        return Vec::new();
    };
    // Its generator, or the Model a baked plan's parts are in.
    let Some(holder) = world.get(part).and_then(Instance::parent) else {
        return Vec::new();
    };
    let Some(holder) = world.get(holder) else {
        return Vec::new();
    };
    holder
        .children()
        .iter()
        .filter(|&&sibling| sibling != part)
        .filter_map(|&sibling| {
            world
                .get(sibling)?
                .children()
                .iter()
                .copied()
                .find(|&child| {
                    world.get(child).is_some_and(|child| {
                        child.class() == ClassName::Fracture
                            && group_of(child).as_ref() == Some(&group)
                    })
                })
        })
        .collect()
}

/// A Fracture's `DebrisLifetime` in seconds, infinite for 0 or less.
pub(crate) fn debris_lifetime(world: &World, fracture: InstanceId) -> f64 {
    world
        .get(fracture)
        .and_then(|instance| instance.property("DebrisLifetime"))
        .and_then(Value::as_number)
        .filter(|seconds| *seconds > 0.0)
        .unwrap_or(f64::INFINITY)
}

/// The box a part's shape fills at `size`: a Ball's diameter is its
/// smallest side, and a Cylinder or Capsule is as wide as the smaller of
/// Y and Z. A MeshPart (no `Shape`) and a Block or Wedge fill the whole box.
fn shape_bounds(shape: Option<PartType>, size: Vec3) -> Vec3 {
    let round = size.y.min(size.z);
    match shape {
        Some(PartType::Ball) => Vec3::splat(size.min_element()),
        Some(PartType::Cylinder | PartType::Capsule) => Vec3::new(size.x, round, round),
        _ => size,
    }
}

/// A Fracture's pieces where they'd be in its part as it is now, and how
/// they're connected: for the editor's view of a Fracture (AP3d).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FractureConnections {
    /// Each piece's middle, in the world.
    pub pieces: Vec<Vector3>,
    /// The pieces sharing a face, as indices into `pieces`.
    pub links: Vec<(u32, u32)>,
    /// The pieces an anchored part stands on.
    pub supports: Vec<u32>,
    /// False when the pieces were generated without their connections
    /// (before AP3a), or don't match them: Generate again.
    pub connected: bool,
}

/// The pieces and connections of the Fracture `fracture` in its part as it
/// is now. `None` if it isn't in a part or its pieces haven't been
/// generated or can't be read. Reads the pieces file each time, so a
/// caller drawing it every frame keeps the answer until the part changes.
pub fn fracture_connections(
    world: &World,
    assets: &Assets,
    fracture: InstanceId,
) -> Option<FractureConnections> {
    let mut files = PieceFiles::default();
    let layout = Layout::of(world, assets, &mut files, fracture)?;
    let pieces = layout
        .placed
        .iter()
        .map(|&(_, center, _)| to_vector3(center))
        .collect();
    let graph = files
        .get(assets, pieces_id(world.get(fracture)?))?
        .graph
        .clone()
        .filter(|graph| {
            graph.pieces.len() == layout.placed.len()
                && graph
                    .pieces
                    .iter()
                    .zip(&layout.placed)
                    .all(|(piece, (object, _, _))| piece.name == *object)
        });
    let Some(graph) = graph else {
        return Some(FractureConnections {
            pieces,
            ..FractureConnections::default()
        });
    };
    Some(FractureConnections {
        pieces,
        links: graph.links.iter().map(|link| (link.a, link.b)).collect(),
        supports: graph.supports.clone(),
        connected: true,
    })
}

/// A Fracture's pieces file, read once and kept (AP3c): reading a
/// 200-piece file took half a second, so it's read when the Fracture
/// first syncs rather than when it's hit.
pub(crate) struct PieceFile {
    /// The whole file as one model, which is the part's shape.
    pub(crate) whole: Arc<Model>,
    /// Each piece by object name, in the file's order.
    pub(crate) pieces: Vec<(String, Arc<Model>)>,
    /// Its connections (`.fracture.json`, AP3a), if it has them.
    pub(crate) graph: Option<Arc<FractureGraph>>,
}

/// The piece files read so far, by `PiecesId`, and what each Fracture
/// was prepared for.
#[derive(Default)]
pub(crate) struct PieceFiles {
    files: BTreeMap<String, Arc<PieceFile>>,
    /// Each Fracture's file and its part's size and shape when its pieces'
    /// collision shapes were made.
    prepared: BTreeMap<InstanceId, (Arc<PieceFile>, Vector3, Option<PartType>)>,
}

impl PieceFiles {
    /// The pieces file `file`, read the first time and again once its
    /// model has been reloaded. `None` if it can't be read or has no pieces.
    pub(crate) fn get(&mut self, assets: &Assets, file: &str) -> Option<Arc<PieceFile>> {
        if let Some(known) = self.files.get(file)
            && assets
                .model_blocking(file)
                .is_some_and(|whole| Arc::ptr_eq(&whole, &known.whole))
        {
            return Some(known.clone());
        }
        let Some(read) = PieceFile::read(assets, file) else {
            self.files.remove(file);
            return None;
        };
        let read = Arc::new(read);
        self.files.insert(file.to_owned(), read.clone());
        Some(read)
    }

    /// Reads the Fracture `fracture`'s pieces and makes their collision
    /// shapes at the size they'd have in its part as it is now (shapes are
    /// kept by model and size), unless that's done already: breaking it
    /// then only makes the pieces. Called at every sync, so the check is
    /// cheap.
    pub(crate) fn prepare(&mut self, world: &World, assets: &Assets, fracture: InstanceId) {
        let Some(instance) = world.get(fracture) else {
            return;
        };
        let Some(file) = self.get(assets, pieces_id(instance)) else {
            return;
        };
        let Some(part) = instance.parent().and_then(|part| world.get(part)) else {
            return;
        };
        let size = part.property("Size").and_then(Value::as_vector3);
        let shape = part.property("Shape").and_then(Value::as_part_type);
        let (Some(size), true) = (size, part.class().is_base_part()) else {
            return;
        };
        if let Some((known, known_size, known_shape)) = self.prepared.get(&fracture)
            && Arc::ptr_eq(known, &file)
            && (*known_size, *known_shape) == (size, shape)
        {
            return;
        }
        self.prepared.insert(fracture, (file, size, shape));
        let Some(layout) = Layout::of(world, assets, self, fracture) else {
            return;
        };
        let file = &self.prepared[&fracture].0;
        for ((_, model), (_, _, size)) in file.pieces.iter().zip(&layout.placed) {
            let form = Form::Mesh(Some(model.clone()), Fidelity::Default);
            // As the piece will read it: through the world's numbers.
            let _ = collider(&form, to_vec3(to_vector3(*size)));
        }
    }

    /// Forgets the Fractures that aren't in `world` any more.
    pub(crate) fn forget_gone(&mut self, world: &World) {
        self.prepared
            .retain(|&fracture, _| world.contains(fracture));
    }
}

impl PieceFile {
    fn read(assets: &Assets, file: &str) -> Option<Self> {
        // An asset ID says nothing of the format: its path does.
        let resolved = &*assets.resolve(file);
        let format = ModelFormat::of(std::path::Path::new(resolved))?;
        let bytes = assets.read_file(resolved).ok()?;
        let names: Vec<String> = list_objects(&bytes, format)
            .ok()?
            .into_iter()
            .filter(|object| object.has_mesh())
            .map(|object| object.path)
            .collect();
        // The whole file and every piece, from one read of it.
        let ids: Vec<String> = std::iter::once(resolved.to_owned())
            .chain(names.iter().map(|name| format!("{resolved}#{name}")))
            .collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let mut models = assets.models_blocking(&ids).into_iter();
        let whole = models.next()??;
        let pieces: Vec<_> = names
            .into_iter()
            .zip(models)
            .filter_map(|(name, model)| Some((name, model?)))
            .collect();
        if pieces.is_empty() {
            return None;
        }
        let graph = fracture_graph_path(resolved)
            .and_then(|path| assets.read_file(&path).ok())
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| FractureGraph::from_json(&text).ok())
            .map(Arc::new);
        Some(Self {
            whole,
            pieces,
            graph,
        })
    }
}

/// Ages every shatter's pieces by `seconds`: fading them out toward the
/// end of their lifetime, and destroying them at its end. Drops the ones
/// that are gone (destroyed here, or by a script).
pub(crate) fn age(world: &mut World, debris: &mut Vec<Debris>, seconds: f64) {
    debris.retain_mut(|shatter| {
        if !world.contains(shatter.model) {
            return false;
        }
        shatter.age += seconds;
        if shatter.age >= shatter.lifetime {
            let _ = world.destroy(shatter.model);
            return false;
        }
        let fade = FADE_SECONDS.min(shatter.lifetime);
        let faded = ((shatter.age - (shatter.lifetime - fade)) / fade).clamp(0.0, 1.0);
        if faded > 0.0 {
            for &(piece, start) in &shatter.pieces {
                let now = start + (1.0 - start) * faded;
                if world.contains(piece) {
                    let _ = world.set_property(piece, "Transparency", Value::Number(now));
                }
            }
        }
        true
    });
}
