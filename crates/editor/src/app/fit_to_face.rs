//! Prefabs that fit the face they're dropped on, the way a door or window
//! family takes the size of the wall face it's hosted in (tool comparison
//! stage 7b; `docs/editor/assets.md`, Fit to face). A prefab opts in with
//! the attribute `FitToFace` on its top object; the Assets panel's
//! right-click **Fits the face it's dropped on** writes it into the file.
//!
//! Dropped on a part's face, the prefab is turned so its thinnest side
//! lies against the face, then made the face's size: when its top object
//! has `Width`, `Height` or `Depth` number attributes (the parameters its
//! sketches' formulas use) those are set, so it's made again at that size;
//! otherwise its parts are stretched across the face, keeping their
//! thickness. Last it's moved so its back sits on the face, centred. All of
//! it happens before the drop's undo step is written, so the drop stays one
//! step.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_project::{self as project, Prefabs};
use axcenity_render::glam::{Quat, Vec3};
use axcenity_scene::{orientation_from_rotation, rotation_from_orientation};

use super::EditorApp;
use super::assets::with_descendants;
use crate::asset_browser::display_name;
use crate::gizmo::Pose;
use crate::history::TextChange;

/// The attribute a prefab's top object has to fit faces.
pub(crate) const FIT_TO_FACE: &str = "FitToFace";

/// The parameters a fitting prefab can have, set to the face's size.
const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const DEPTH: &str = "Depth";

/// One side of a part's box, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    pub centre: Vec3,
    /// Out of the part.
    pub normal: Vec3,
    /// Along the face. On an upright face `up` points up and `across` is
    /// level, to the right seen from outside; on a flat one `across` is
    /// the side nearer the world's X and `up` the other.
    pub across: Vec3,
    pub up: Vec3,
    pub width: f32,
    pub height: f32,
}

impl Face {
    /// The world's own axes, for measuring along them.
    const WORLD: Face = Face {
        centre: Vec3::ZERO,
        normal: Vec3::Z,
        across: Vec3::X,
        up: Vec3::Y,
        width: 0.0,
        height: 0.0,
    };

    /// Lying flat (a floor's or table's top, a ceiling): its `up` is then
    /// its depth.
    pub fn flat(&self) -> bool {
        self.normal.y.abs() > 0.7
    }
}

/// The side of `part`'s box that `normal` (in the world) comes out of.
pub(crate) fn face_of(world: &World, part: InstanceId, normal: Vec3) -> Option<Face> {
    let instance = world.get(part)?;
    if !instance.class().is_base_part() {
        return None;
    }
    let pose = Pose::of(instance)?;
    let local = pose.rotation.inverse() * normal.normalize_or_zero();
    let axis = (0..3).max_by(|&a, &b| local[a].abs().total_cmp(&local[b].abs()))?;
    let unit = |i: usize| pose.rotation * Vec3::AXES[i];
    let out = unit(axis) * local[axis].signum();
    let centre = pose.position + out * pose.size[axis] / 2.0;
    let [i, j] = match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let flat = out.y.abs() > 0.7;
    let (across, up) = if flat {
        if unit(i).x.abs() >= unit(j).x.abs() {
            (i, j)
        } else {
            (j, i)
        }
    } else if unit(i).y.abs() >= unit(j).y.abs() {
        (j, i)
    } else {
        (i, j)
    };
    let (mut across_dir, mut up_dir) = (unit(across), unit(up));
    if flat {
        if across_dir.x < 0.0 {
            across_dir = -across_dir;
        }
        // Towards the camera's usual side (+Z), so it reads the same way
        // from above as an upright face does from outside.
        if up_dir.z < 0.0 {
            up_dir = -up_dir;
        }
    } else {
        if up_dir.y < 0.0 {
            up_dir = -up_dir;
        }
        // Right-handed seen from outside: across × up comes out of it.
        if across_dir.cross(up_dir).dot(out) < 0.0 {
            across_dir = -across_dir;
        }
    }
    Some(Face {
        centre,
        normal: out,
        across: across_dir,
        up: up_dir,
        width: pose.size[across],
        height: pose.size[up],
    })
}

/// Whether what was dropped (`ids`, one top object) asks to fit faces.
pub(crate) fn wanted(world: &World, ids: &[InstanceId]) -> bool {
    let [only] = ids else {
        return false;
    };
    world
        .get(*only)
        .and_then(|instance| instance.attribute(FIT_TO_FACE))
        .is_some_and(|value| *value == Value::Bool(true))
}

/// How the dropped prefab took the face's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fitted {
    /// Its `Width`, `Height` or `Depth` parameters were set.
    Parameters,
    /// Its parts were stretched.
    Stretched,
}

/// Turns, sizes and places `ids` (the dropped prefab, not yet in the
/// world's tree) on `face`. `measure` gives the prefab's box along a
/// face's `across`, `up` and `normal` (as x, y and z) as it would be made:
/// [`extent_on`] for plain parts; [`made_extent`] counts what its sketches
/// make too, at the size its parameters give. `None` when there's nothing
/// with a size.
pub(crate) fn fit(
    world: &mut World,
    ids: &[InstanceId],
    face: &Face,
    measure: impl Fn(&World, &[InstanceId], &Face) -> Option<(Vec3, Vec3)>,
) -> Option<Fitted> {
    // Its box along the world's axes, as it comes.
    let (min, max) = measure(world, ids, &Face::WORLD)?;
    // Its thinnest side against the face.
    let extent = max - min;
    let thin = (0..3)
        .min_by(|&a, &b| extent[a].total_cmp(&extent[b]))
        .unwrap_or(2);
    let thin_axis = Vec3::AXES[thin];
    let towards = if thin_axis.dot(face.normal) >= 0.0 {
        face.normal
    } else {
        -face.normal
    };
    let turn = Quat::from_rotation_arc(thin_axis, towards);
    turn_about(world, ids, (min + max) / 2.0, turn);
    let fitted = if set_parameters(world, ids[0], face) {
        Fitted::Parameters
    } else {
        stretch(world, ids, face);
        Fitted::Stretched
    };
    let (low, high) = measure(world, ids, face)?;
    // Its back's middle onto the face's middle.
    let middle = (low + high) / 2.0;
    let back = face.across * middle.x + face.up * middle.y + face.normal * low.z;
    let delta = face.centre - back;
    for id in placed(world, ids) {
        let position = world
            .get(id)
            .and_then(|instance| instance.property("Position"))
            .and_then(Value::as_vector3);
        if let Some(position) = position {
            let _ = world.set_property(id, "Position", to_value(to_vec3(position) + delta));
        }
    }
    Some(fitted)
}

/// What in `ids` (and inside them) has a place in the world of its own:
/// parts, and things standing free such as a light not on a part, and a
/// sketch or floor plan as a whole (its pieces are placed in its plane, so
/// they move with it).
fn placed(world: &World, ids: &[InstanceId]) -> Vec<InstanceId> {
    let frame = |class: ClassName| matches!(class, ClassName::Sketch | ClassName::FloorPlan);
    with_descendants(world, ids)
        .into_iter()
        .filter(|&id| {
            let Some(instance) = world.get(id) else {
                return false;
            };
            let mut up = instance.parent();
            while let Some(parent) = up.and_then(|id| world.get(id)) {
                if frame(parent.class()) {
                    return false;
                }
                up = parent.parent();
            }
            frame(instance.class())
                || Pose::of(instance).is_some()
                || matches!(
                    axcenity_scene::mount_of(world, instance),
                    Some(axcenity_scene::Mount::Free { .. })
                )
        })
        .collect()
}

/// Sets the `Width`, and `Height` or (on a flat face) `Depth`, number
/// attributes the top object has to the face's size. False when it has
/// none of them.
fn set_parameters(world: &mut World, root: InstanceId, face: &Face) -> bool {
    let has = |world: &World, name: &str| {
        world
            .get(root)
            .and_then(|instance| instance.attribute(name))
            .is_some_and(|value| value.as_number().is_some())
    };
    let second = if face.flat() && has(world, DEPTH) {
        DEPTH
    } else {
        HEIGHT
    };
    let mut any = false;
    for (name, size) in [(WIDTH, face.width), (second, face.height)] {
        if has(world, name) {
            let _ = world.set_attribute(root, name, Some(Value::Number(f64::from(size))));
            any = true;
        }
    }
    any
}

/// Everything placed in `ids` turned by `turn` about `centre`.
pub(super) fn turn_about(world: &mut World, ids: &[InstanceId], centre: Vec3, turn: Quat) {
    for id in placed(world, ids) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let (Some(position), orientation) = (vector("Position"), vector("Orientation")) else {
            continue;
        };
        let moved = centre + turn * (to_vec3(position) - centre);
        let _ = world.set_property(id, "Position", to_value(moved));
        if let Some(orientation) = orientation {
            let turned = turn * rotation_from_orientation(orientation);
            let _ = world.set_property(
                id,
                "Orientation",
                Value::Vector3(orientation_from_rotation(turned)),
            );
        }
    }
}

/// Stretches the parts in `ids` across the face, so their box is the
/// face's width and height; their thickness stays.
fn stretch(world: &mut World, ids: &[InstanceId], face: &Face) {
    let Some((low, high)) = extent_on(world, ids, face) else {
        return;
    };
    let span = high - low;
    let scale = |span: f32, size: f32| if span > 1e-4 { size / span } else { 1.0 };
    let (sa, su) = (scale(span.x, face.width), scale(span.y, face.height));
    let middle = (low + high) / 2.0;
    let centre = face.across * middle.x + face.up * middle.y + face.normal * middle.z;
    for id in placed(world, ids) {
        let Some(pose) = world.get(id).and_then(Pose::of) else {
            continue;
        };
        let d = pose.position - centre;
        let moved = centre
            + face.across * (d.dot(face.across) * sa)
            + face.up * (d.dot(face.up) * su)
            + face.normal * d.dot(face.normal);
        // Each of a part's sides grows by how much it lies along the
        // face's two ways (exact for parts square to the face).
        let grow = |axis: Vec3| {
            axis.dot(face.across).abs() * sa
                + axis.dot(face.up).abs() * su
                + axis.dot(face.normal).abs()
        };
        let size = pose.size * Vec3::from_array(Vec3::AXES.map(|axis| grow(pose.rotation * axis)));
        let _ = world.set_property(id, "Position", to_value(moved));
        let _ = world.set_property(id, "Size", to_value(size));
    }
}

/// The parts' box measured along the face's `across`, `up` and `normal`
/// (as x, y and z).
pub(crate) fn extent_on(world: &World, ids: &[InstanceId], face: &Face) -> Option<(Vec3, Vec3)> {
    let mut found: Option<(Vec3, Vec3)> = None;
    for id in with_descendants(world, ids) {
        let Some(pose) = world.get(id).and_then(Pose::of) else {
            continue;
        };
        let half = pose.size / 2.0;
        for corner in 0..8 {
            let sign = Vec3::new(
                if corner & 1 == 0 { -1.0 } else { 1.0 },
                if corner & 2 == 0 { -1.0 } else { 1.0 },
                if corner & 4 == 0 { -1.0 } else { 1.0 },
            );
            let p = pose.position + pose.rotation * (half * sign);
            let on = Vec3::new(p.dot(face.across), p.dot(face.up), p.dot(face.normal));
            found = Some(match found {
                Some((a, b)) => (a.min(on), b.max(on)),
                None => (on, on),
            });
        }
    }
    found
}

/// [`extent_on`] for `ids` with what their sketches, floor plans and
/// other generators make, worked out on a copy (the world's own are made
/// again on the next frame).
pub(crate) fn made_extent(
    world: &World,
    ids: &[InstanceId],
    face: &Face,
    assets: &Assets,
) -> Option<(Vec3, Vec3)> {
    let mut scratch = World::new();
    let workspace = scratch.workspace();
    let mut copies = Vec::new();
    for &id in ids {
        let copy = scratch.copy_from(world, id).ok()?;
        let _ = scratch.set_parent(copy, Some(workspace));
        copies.push(copy);
    }
    axcenity_procedural::Generators::default().update(&mut scratch, assets);
    extent_on(&scratch, &copies, face)
}

impl EditorApp {
    /// Fits the dropped prefab `ids` to the face of `part` that `normal`
    /// comes out of, when it asks to (see the module's notes). False when
    /// it was left to be placed as usual.
    pub(super) fn fit_to_face(
        &mut self,
        ids: &[InstanceId],
        part: Option<InstanceId>,
        normal: Vec3,
    ) -> bool {
        if !wanted(&self.world, ids) {
            return false;
        }
        let Some(face) = part.and_then(|part| face_of(&self.world, part, normal)) else {
            return false;
        };
        let assets = &self.assets;
        fit(&mut self.world, ids, &face, |world, ids, face| {
            made_extent(world, ids, face, assets)
        })
        .is_some()
    }

    /// Ticks or unticks the prefab file at `path`'s **Fits the face it's
    /// dropped on**: its top objects' `FitToFace` attribute. One undo step
    /// with the file and the copies brought up to date.
    pub(in crate::app) fn set_prefab_fits(&mut self, path: &str, fits: bool) {
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        if self.playing() {
            return;
        }
        let source = match Prefabs::in_folder(&folder).source(path) {
            Ok(source) => source,
            Err(err) => {
                self.output
                    .error(format!("Could not change `{path}`: {err}"));
                return;
            }
        };
        let mut source = (*source).clone();
        for &root in &source.roots {
            let value = fits.then_some(Value::Bool(true));
            let _ = source.world.set_attribute(root, FIT_TO_FACE, value);
        }
        let text = project::write_prefab(&source.world, &source.roots);
        let old = std::fs::read_to_string(folder.join(path)).ok();
        if let Err(err) = project::write_script(&folder, path, &text) {
            self.output
                .error(format!("Could not change `{path}`: {err}"));
            return;
        }
        let before = self.world.clone();
        self.refresh_prefab_copies();
        let name = display_name(path);
        let what = if fits {
            format!("Fit {name} to faces")
        } else {
            format!("Stop fitting {name} to faces")
        };
        self.history.record_world_and_files(
            &mut self.world,
            what,
            before,
            vec![TextChange {
                path: path.to_owned(),
                before: old,
                after: Some(text),
            }],
        );
        self.asset_browser.refresh();
    }
}

/// Whether the prefab file's text has `FitToFace` on every top object.
pub(crate) fn prefab_fits(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|json| {
        json["instances"].as_array().is_some_and(|tops| {
            !tops.is_empty()
                && tops
                    .iter()
                    .all(|top| top["attributes"][FIT_TO_FACE] == serde_json::Value::Bool(true))
        })
    })
}

fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn to_value(v: Vec3) -> Value {
    Value::Vector3(Vector3::new(v.x, v.y, v.z))
}
