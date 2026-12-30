//! End drops the selection onto the surface below (step 13 of the building
//! tools plan, as Unreal's End does): each selected thing that isn't inside
//! another goes straight down until its box rests on the first surface
//! under it (a part or the terrain), as one undo step. The lowest go first,
//! so a stack of selected things lands on itself. Something with nothing
//! under it stays where it is, and the Output says so.

use axcenity_core::{InstanceId, Value, Vector3, World};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;

use super::assets::{bounds, with_descendants};
use super::*;

/// How far inside a box's footprint the corner rays start, as a share of
/// its half size, so two boxes side by side don't count as one under the
/// other.
const INSET: f32 = 0.9;

/// How far `ids` (and what's inside them) must go up or down for their box
/// to rest on what's under it: the highest of the surfaces met by rays
/// straight down from the box's middle height, at its middle and near its
/// four bottom corners, leaving `ids` themselves out; MeshParts by their
/// models (`pick_drawn`). `None` with nothing under it.
pub(super) fn drop_distance(world: &World, assets: &Assets, ids: &[InstanceId]) -> Option<f32> {
    let (min, max) = bounds(world, ids)?;
    let own = with_descendants(world, ids);
    let middle = (min + max) / 2.0;
    let half = (max - min) / 2.0 * INSET;
    let starts = [
        Vec3::ZERO,
        Vec3::new(half.x, 0.0, half.z),
        Vec3::new(-half.x, 0.0, half.z),
        Vec3::new(half.x, 0.0, -half.z),
        Vec3::new(-half.x, 0.0, -half.z),
    ];
    starts
        .into_iter()
        .filter_map(|offset| {
            let ray = axcenity_scene::Ray {
                origin: middle + offset,
                direction: Vec3::NEG_Y,
            };
            // As drawn: a MeshPart by its model, so a room's baseboard
            // doesn't hold it up across the floor its box covers.
            let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, _| !own.contains(&id))?;
            Some(ray.at(hit.distance).y)
        })
        .max_by(f32::total_cmp)
        .map(|top| top - min.y)
}

impl EditorApp {
    /// End: drops every selected thing onto the surface below it.
    pub(super) fn drop_selection_to_surface(&mut self) {
        if self.playing() {
            return;
        }
        let mut roots: Vec<(InstanceId, f32)> = self
            .selection_roots()
            .into_iter()
            .filter_map(|id| Some((id, bounds(&self.world, &[id])?.0.y)))
            .collect();
        if roots.is_empty() {
            return;
        }
        // Lowest first, so what's stacked on another selected thing lands
        // on it where it ends up.
        roots.sort_by(|a, b| a.1.total_cmp(&b.1));
        // Each one is moved as it's worked out, so the next sees where it
        // landed; then everything goes back and the moves are made as one
        // undo step.
        let ids: Vec<InstanceId> = roots.iter().map(|&(id, _)| id).collect();
        let moved = with_descendants(&self.world, &ids);
        let before: Vec<Option<Vector3>> =
            moved.iter().map(|&id| position(&self.world, id)).collect();
        let mut stayed = Vec::new();
        for &id in &ids {
            match drop_distance(&self.world, &self.assets, &[id]) {
                Some(by) if by.abs() > 1e-4 => {
                    super::assets::shift(&mut self.world, &[id], Vec3::Y * by);
                }
                Some(_) => {}
                None => stayed.push(id),
            }
        }
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        for (&id, &was) in moved.iter().zip(&before) {
            let (Some(was), Some(now)) = (was, position(&self.world, id)) else {
                continue;
            };
            if was != now {
                let _ = self.world.set_property(id, "Position", Value::Vector3(was));
                edits.push((id, vec![Edit::Property("Position", Value::Vector3(now))]));
            }
        }
        if !edits.is_empty() {
            let label = match ids.as_slice() {
                [only] => format!(
                    "Drop {} to the surface",
                    self.world.get(*only).map_or("", |i| i.name())
                ),
                _ => format!("Drop {} items to the surface", ids.len()),
            };
            self.change_many(Field::Property("Position"), label, edits);
            self.history.seal();
        }
        match stayed.as_slice() {
            [] => {}
            [only] => {
                let name = self
                    .world
                    .get(*only)
                    .map_or_else(String::new, |i| i.name().to_owned());
                self.output.info(tr_args(
                    "Nothing is under {name} to drop it onto.",
                    &[("name", &name)],
                ));
            }
            _ => self.output.info(tr(
                "Some of the selection has nothing under it to drop onto.",
            )),
        }
    }
}

fn position(world: &World, id: InstanceId) -> Option<Vector3> {
    world
        .get(id)?
        .property("Position")
        .and_then(Value::as_vector3)
}
