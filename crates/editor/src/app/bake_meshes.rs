//! Bake as Meshes (architecture plan phase F): a floor plan's building
//! baked as Bake does it (`floor_plans.rs`), then each level's parts merged
//! into one MeshPart by Group as Mesh's code (`mesh_edit::group`), so a
//! house is a handful of objects to draw instead of hundreds of parts.
//!
//! Each level's Model keeps its own merged mesh (the levels above stay
//! Models inside it, so they can still be hidden or moved on their own).
//! The merged model keeps every part's look as a material slot and what
//! each part collided as as its collision pieces, and the engine makes its
//! levels of detail when it loads it, as for any model. Parts that differ
//! in how they behave (`group_mesh::FROM_FIRST`: CanCollide, CastShadow
//! and the rest) go into separate meshes, so a see-through part that
//! doesn't collide stays one that doesn't. Parts that aren't anchored or
//! hold anything (a script, a prompt, a constraint, a breakable plan's
//! Fracture) stay as they are, so a door that opens in Play keeps working
//! and glass that shatters still does. Paint is the exception: a part
//! holding only a SurfacePaint (a painted wall, a room's wall paint) goes
//! in, and the mesh gets one SurfacePaint with all their looks, its mask
//! laid where their sides now are (`paint_frame::merge_paint`); parts
//! with more looks between them than a SurfacePaint holds go into
//! separate meshes.
//!
//! The whole of it is one undo step: Bake's own step is dropped and one
//! step from the world as it was before the bake is recorded instead.

use std::path::Path;

use axcenity_core::surface_paint::MAX_PAINT_LAYERS;
use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_mesh_edit::{GroupMode, Grouped};
use axcenity_procedural::paint_frame;

use super::EditorApp;
use super::group_mesh::{FROM_FIRST, built_in_embedded, grouped_mesh_part, precise_collision};

/// What merging one building did, for the Output line and the tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct MergedBuilding {
    /// Parts that went into meshes.
    pub parts: usize,
    /// MeshParts made.
    pub meshes: usize,
    /// Parts left as they were (moving, scripted, or alone in their kind).
    pub kept: usize,
    /// Triangles before and after merging.
    pub triangles_before: usize,
    pub triangles_after: usize,
    /// Material slots across the meshes.
    pub materials: usize,
}

/// One mesh to make: the parts going into it and the level holding them.
struct Batch {
    level: InstanceId,
    parts: Vec<InstanceId>,
}

impl EditorApp {
    /// Bake as Meshes for a FloorPlan or anything in one: Bake, then each
    /// level's parts merged into one MeshPart, as one undo step. If the
    /// parts can't be merged the bake stays as ordinary parts and the
    /// Output says why.
    pub(super) fn bake_floor_plan_as_meshes(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the building's meshes are saved in it.");
            return;
        };
        let steps = self.history.undo_labels().len();
        let before = self.world.clone();
        self.bake_floor_plan(plan);
        if self.history.undo_labels().len() == steps {
            // Bake said why it didn't.
            return;
        }
        let Some(model) = self.selected else {
            return;
        };
        let name = self
            .world
            .get(model)
            .map_or_else(|| "Building".to_owned(), |i| i.name().to_owned());
        let merged = match self.merge_building(&folder, model) {
            Ok(merged) => merged,
            Err(problem) => {
                self.output.warning(format!(
                    "Baked {name} as parts, but couldn't merge them into meshes: {problem}"
                ));
                return;
            }
        };
        self.history.discard_top(&mut self.world);
        self.history
            .record_world(&mut self.world, format!("Bake {name} as Meshes"), before);
        self.select_from_viewport(Some(model));
        self.output.info(format!(
            "Baked {name} as {} {} from {} parts ({} triangles from {}, {} {}); {} parts kept as they were.",
            merged.meshes,
            if merged.meshes == 1 { "mesh" } else { "meshes" },
            merged.parts,
            merged.triangles_after,
            merged.triangles_before,
            merged.materials,
            if merged.materials == 1 { "material" } else { "materials" },
            merged.kept,
        ));
    }

    /// Merges the parts of the baked building `model` (and of each level
    /// Model inside it) into MeshParts saved in the project `folder`.
    /// Nothing in the world changes unless every mesh could be made.
    pub(in crate::app) fn merge_building(
        &mut self,
        folder: &Path,
        model: InstanceId,
    ) -> Result<MergedBuilding, String> {
        let mut levels = vec![model];
        levels.extend(
            self.world
                .descendants(model)
                .into_iter()
                .filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::Model)),
        );
        let mut merged = MergedBuilding::default();
        let mut batches = Vec::new();
        for &level in &levels {
            let (level_batches, kept) = self.batches_of(level);
            merged.kept += kept;
            batches.extend(level_batches);
        }
        // Everything is read and saved first, so a problem changes nothing.
        let mut made: Vec<(Batch, Grouped, String, String)> = Vec::new();
        let mut counts: Vec<(InstanceId, usize)> = Vec::new();
        for batch in batches {
            let mut sources = Vec::with_capacity(batch.parts.len());
            for &part in &batch.parts {
                let (mut source, _notes) = axcenity_mesh_edit::group_source_with(
                    &self.world,
                    &self.assets,
                    part,
                    built_in_embedded,
                )?;
                precise_collision(&self.world, &self.assets, part, &mut source);
                sources.push(source);
            }
            let grouped = axcenity_mesh_edit::group_with_mode(&sources, GroupMode::MultiMaterial)?;
            let level_name = self
                .world
                .get(batch.level)
                .map_or_else(String::new, |i| i.name().to_owned());
            let number = match counts.iter_mut().find(|(level, _)| *level == batch.level) {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    counts.push((batch.level, 1));
                    1
                }
            };
            let mesh_name = if number == 1 {
                format!("{level_name} Mesh")
            } else {
                format!("{level_name} Mesh {number}")
            };
            let path = axcenity_mesh_edit::save_group(folder, &self.assets, &mesh_name, &grouped)?;
            made.push((batch, grouped, path, mesh_name));
        }
        for (batch, grouped, path, mesh_name) in made {
            merged.parts += batch.parts.len();
            merged.meshes += 1;
            merged.triangles_before += grouped.stats.triangles_before;
            merged.triangles_after += grouped.stats.triangles_after;
            merged.materials += grouped.looks.len();
            let mesh =
                grouped_mesh_part(&mut self.world, &grouped, &path, &mesh_name, batch.parts[0]);
            let _ = self.world.set_parent_at(mesh, batch.level, 0);
            paint_frame::merge_paint(&mut self.world, &batch.parts, mesh);
            for part in batch.parts {
                let _ = self.world.destroy(part);
            }
        }
        Ok(merged)
    }

    /// The level Model `level`'s own parts in batches that each become one
    /// mesh (parts that behave alike, two or more), and how many of its
    /// parts stay as they are.
    fn batches_of(&self, level: InstanceId) -> (Vec<Batch>, usize) {
        let children = self
            .world
            .get(level)
            .map(|instance| instance.children().to_vec())
            .unwrap_or_default();
        let mut kinds: Vec<(String, Vec<InstanceId>)> = Vec::new();
        let mut kept = 0;
        for child in children {
            let Some(instance) = self.world.get(child) else {
                continue;
            };
            let class = instance.class();
            if !class.is_base_part() {
                continue;
            }
            let anchored = instance.property("Anchored").and_then(Value::as_bool) == Some(true);
            // A painted wall goes in, its paint carried onto the mesh.
            let holds = !instance.children().is_empty()
                && !paint_frame::holds_only_paint(&self.world, child);
            // An unseen wall that stops only characters (a railing's
            // guard, `core::STOPS_CHARACTERS`) has nothing to draw, and a
            // merged mesh can't carry its attribute: it stays a part, so
            // people still walk into the baked railing.
            let stops_characters = instance
                .attribute(axcenity_core::STOPS_CHARACTERS)
                .and_then(Value::as_bool)
                == Some(true);
            if class == ClassName::NegateOperation || !anchored || holds || stops_characters {
                kept += 1;
                continue;
            }
            let key: String = FROM_FIRST
                .iter()
                .map(|name| format!("{name}={:?};", instance.property(name)))
                .collect();
            match kinds.iter_mut().find(|(seen, _)| *seen == key) {
                Some((_, parts)) => parts.push(child),
                None => kinds.push((key, vec![child])),
            }
        }
        let mut batches = Vec::new();
        for (_, parts) in kinds {
            for parts in self.within_paint_layers(parts) {
                if parts.len() < 2 {
                    kept += parts.len();
                } else {
                    batches.push(Batch { level, parts });
                }
            }
        }
        (batches, kept)
    }

    /// `parts` split, in order, so the looks painted on each group's parts
    /// fit one SurfacePaint's layers (a merged mesh's paint).
    fn within_paint_layers(&self, parts: Vec<InstanceId>) -> Vec<Vec<InstanceId>> {
        let mut groups: Vec<(Vec<InstanceId>, Vec<String>)> = Vec::new();
        for part in parts {
            let looks = paint_frame::paint_looks(&self.world, part);
            let fits = |seen: &Vec<String>| {
                let new = looks.iter().filter(|look| !seen.contains(look)).count();
                seen.len() + new <= MAX_PAINT_LAYERS
            };
            let group = match groups.iter_mut().find(|(_, seen)| fits(seen)) {
                Some(group) => group,
                None => {
                    groups.push((Vec::new(), Vec::new()));
                    groups.last_mut().unwrap()
                }
            };
            for look in looks {
                if !group.1.contains(&look) {
                    group.1.push(look);
                }
            }
            group.0.push(part);
        }
        groups.into_iter().map(|(parts, _)| parts).collect()
    }
}
