//! Bake for a breakable floor plan (weathering stage 4): the parts it made
//! that can break keep breaking once they're ordinary parts.
//!
//! What a plan makes is never saved, so the pieces of its glass, doors and
//! railings are cut in memory (`procedural::breakable`,
//! `:runtime/breakable-<hash>.glb`). Bake saves each such file in the
//! project's models folder under the same name (`breakable-<hash>.pieces.glb`,
//! once however many panes share it) and points the Fractures at it. A door
//! leaf's parts break together by their `BreaksWith` group, among the parts
//! beside them: in the plan each opening holds its own, but baked they
//! share a Model, so each opening's groups get its name and number first.

use std::path::Path;

use axcenity_assets::{Assets, MODELS_FOLDER};
use axcenity_core::breakable::BREAKS_WITH;
use axcenity_core::{ClassName, InstanceId, Value, World};

/// What every in-memory pieces file is named from.
const IN_MEMORY: &str = ":runtime/breakable-";

/// Every Fracture in a part `plan`'s items (and its levels above) made
/// whose pieces are kept in memory, and that file.
pub(super) fn pieces_in_memory(world: &World, plan: InstanceId) -> Vec<(InstanceId, String)> {
    let mut out = Vec::new();
    for (_, part) in made_parts(world, plan) {
        let Some(part) = world.get(part) else {
            continue;
        };
        for &child in part.children() {
            let Some(fracture) = world.get(child) else {
                continue;
            };
            if fracture.class() != ClassName::Fracture {
                continue;
            }
            if let Some(Value::String(file)) = fracture.property("PiecesId")
                && file.starts_with(IN_MEMORY)
            {
                out.push((child, file.clone()));
            }
        }
    }
    out
}

/// Saves the pieces files `fractures` use in the project `folder` and
/// points each Fracture at its saved file. Nothing changes in the world
/// unless every file could be saved.
pub(super) fn save_pieces(
    world: &mut World,
    assets: &Assets,
    folder: &Path,
    fractures: &[(InstanceId, String)],
) -> Result<(), String> {
    let models = folder.join(MODELS_FOLDER);
    let mut saved: Vec<(&str, String)> = Vec::new();
    for (_, file) in fractures {
        if saved.iter().any(|(seen, _)| seen == file) {
            continue;
        }
        let path = saved_name(file);
        let on_disk = folder.join(&path);
        if !on_disk.exists() {
            let bytes = assets.read_file(file)?;
            std::fs::create_dir_all(&models)
                .map_err(|err| format!("Could not make the folder `{MODELS_FOLDER}`: {err}"))?;
            std::fs::write(&on_disk, bytes)
                .map_err(|err| format!("Could not write `{path}`: {err}"))?;
            assets.forget(&path);
        }
        saved.push((file, path));
    }
    for (fracture, file) in fractures {
        if let Some((_, path)) = saved.iter().find(|(seen, _)| seen == file) {
            let _ = world.set_property(*fracture, "PiecesId", Value::String(path.clone()));
        }
    }
    Ok(())
}

/// The project file an in-memory pieces `file` is saved as.
fn saved_name(file: &str) -> String {
    let stem = file
        .trim_start_matches(":runtime/")
        .trim_end_matches(".glb");
    format!("{MODELS_FOLDER}/{stem}.pieces.glb")
}

/// Gives each of `plan`'s items (and its levels above) its own
/// `BreaksWith` groups (`Door 2/Leaf0`), before their parts are moved
/// into one Model.
pub(super) fn own_groups(world: &mut World, plan: InstanceId) {
    let mut renamed = Vec::new();
    let mut last_item = None;
    let mut number = 0;
    for (item, part) in made_parts(world, plan) {
        if last_item != Some(item) {
            last_item = Some(item);
            number += 1;
        }
        let Some(item_name) = world.get(item).map(|i| i.name().to_owned()) else {
            continue;
        };
        let Some(part) = world.get(part) else {
            continue;
        };
        for &child in part.children() {
            if let Some(Value::String(group)) =
                world.get(child).and_then(|f| f.attribute(BREAKS_WITH))
            {
                renamed.push((child, format!("{item_name} {number}/{group}")));
            }
        }
    }
    for (fracture, group) in renamed {
        let _ = world.set_attribute(fracture, BREAKS_WITH, Some(Value::String(group)));
    }
}

/// Every part `plan`'s items (and its levels above) made, with the item
/// that made it, in order.
fn made_parts(world: &World, plan: InstanceId) -> Vec<(InstanceId, InstanceId)> {
    let Some(instance) = world.get(plan) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &item in instance.children() {
        let Some(child) = world.get(item) else {
            continue;
        };
        if child.class() == ClassName::FloorPlan {
            out.extend(made_parts(world, item));
            continue;
        }
        out.extend(child.children().iter().map(|&part| (item, part)));
    }
    out
}
