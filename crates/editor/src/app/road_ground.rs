//! The ground a road leaves (Paul's choice, 2026-12-25: "removing a road
//! smooths its ground back"). A road's Apply levels and paints a strip of
//! terrain. When the road is deleted, loses a point, or has a point dragged
//! away, the strip it no longer lays is put back between the land either
//! side (`procedural::ground_back`), then the roads that meet it are laid
//! again, so their own ground (and the dragged road's, at its new place)
//! stays right. Each is one undo step with the change that caused it.

use axcenity_core::TerrainData;
use axcenity_locale::tr_args;
use axcenity_procedural::ground_back;
use axcenity_procedural::paths::PathSettings;
use axcenity_render::glam::{Vec2, Vec3};
use std::sync::Arc;

use super::*;

/// The ground some roads lay: on each terrain, each road's line and
/// settings, as they were before a change.
#[derive(Default)]
pub(super) struct LaidGround {
    roads: Vec<(InstanceId, Vec<Vec3>, PathSettings)>,
}

impl LaidGround {
    pub(super) fn is_empty(&self) -> bool {
        self.roads.is_empty()
    }
}

/// A road point being dragged: the world before the drag, the ground its
/// road laid and what its new shape must keep to, recorded as one step
/// once it's let go (or undone, when it can't be built).
pub(super) struct RoadDrag {
    pub(super) point: InstanceId,
    before: World,
    laid: LaidGround,
    check: Option<super::road_reshape::ReshapeCheck>,
    /// How high the point stood over the ground under it when pressed,
    /// when it was raised (or lowered) off it: dragged, it stays that high
    /// over the ground it's dragged over rather than dropping onto it.
    raise: Option<f32>,
}

impl EditorApp {
    /// The roads (TerrainPaths) that deleting or reshaping `id` changes:
    /// itself, those inside it, or, for a SplinePoint, its Spline's.
    pub(super) fn roads_changed_by(&self, id: InstanceId) -> Vec<InstanceId> {
        let Some(instance) = self.world.get(id) else {
            return Vec::new();
        };
        let holder = match instance.class() {
            ClassName::TerrainPath => return vec![id],
            ClassName::SplinePoint => crate::splines::spline_of(&self.world, id).unwrap_or(id),
            _ => id,
        };
        self.world
            .descendants(holder)
            .into_iter()
            .filter(|&child| {
                self.world
                    .get(child)
                    .is_some_and(|c| c.class() == ClassName::TerrainPath)
            })
            .collect()
    }

    /// The ground `paths` lay now, on every terrain.
    pub(super) fn laid_ground(&self, paths: &[InstanceId]) -> LaidGround {
        let mut laid = LaidGround::default();
        for (terrain, placement) in self.terrains() {
            let Some(data) = self.world.terrain(terrain) else {
                continue;
            };
            let cell = placement.cell_size(data).min_element().max(1e-3);
            for &path in paths {
                let Some(settings) = self.world.get(path).and_then(PathSettings::of) else {
                    continue;
                };
                if let Some((line, _)) =
                    axcenity_procedural::road_line_held(&self.world, path, (cell / 2.0).max(0.25))
                {
                    laid.roads.push((terrain, line, settings));
                }
            }
        }
        laid
    }

    /// Puts back the ground `was` laid where no road lays it now, then lays
    /// again every road that comes near it. No undo step of its own. True
    /// when some of it had nothing kept from before its road (one laid
    /// before the ground was kept) and was smoothed between its banks.
    pub(super) fn put_ground_back(&mut self, was: &LaidGround) -> bool {
        if was.is_empty() {
            return false;
        }
        let roads: Vec<InstanceId> = self
            .world
            .descendants(self.world.workspace())
            .into_iter()
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::TerrainPath)
            })
            .collect();
        let now = self.laid_ground(&roads);
        let mut unkept = false;
        for (terrain, placement) in self.terrains() {
            let Some(data) = self.world.terrain(terrain) else {
                continue;
            };
            let mut data = TerrainData::clone(data);
            let layers = axcenity_terrain::materials::layers(&self.world, terrain);
            let index_of = |wanted: &str| {
                (!wanted.is_empty())
                    .then(|| {
                        layers.iter().position(|&layer| {
                            self.world.get(layer).is_some_and(|l| l.name() == wanted)
                        })
                    })
                    .flatten()
            };
            let kept = |at: Vec2| {
                now.roads
                    .iter()
                    .filter(|(on, ..)| *on == terrain)
                    .any(|(_, line, path)| ground_back::lays_ground_at(line, path, at))
            };
            let mut changed = 0;
            for (on, line, path) in &was.roads {
                if *on != terrain {
                    continue;
                }
                // The ground as it was before the road, where it was kept;
                // else (a road laid before it was) smoothed between its
                // banks.
                let back = ground_back::lay_back(&mut data, &placement, line, path, &kept);
                changed += back.restored + back.foliage;
                if !back.handled.is_empty() || back.foliage > 0 {
                    continue;
                }
                unkept = true;
                let paint = [index_of(&path.layer), index_of(&path.shoulder_layer)];
                changed +=
                    ground_back::smooth_back(&mut data, &placement, line, path, paint, &kept);
            }
            if changed > 0 {
                self.world.set_terrain(terrain, Arc::new(data));
            }
        }
        // The roads beside what was put back lay their own ground again.
        let near = |line: &[Vec3], path: &PathSettings| {
            was.roads.iter().any(|(_, old, old_path)| {
                let reach = ground_back::reach(path) + ground_back::reach(old_path);
                line.iter().any(|p| {
                    old.iter()
                        .any(|q| Vec2::new(p.x - q.x, p.z - q.z).length() <= reach)
                })
            })
        };
        let mut again: Vec<InstanceId> = Vec::new();
        for &road in &roads {
            if again.contains(&road) {
                continue;
            }
            let laid = self.laid_ground(&[road]);
            if laid.roads.iter().any(|(_, line, path)| near(line, path)) {
                again.push(road);
            }
        }
        for road in again {
            let Some(settings) = self.world.get(road).and_then(PathSettings::of) else {
                continue;
            };
            let name = self
                .world
                .get(road)
                .and_then(|r| r.parent())
                .and_then(|s| self.world.get(s))
                .map(|s| s.name().to_owned())
                .unwrap_or_default();
            self.apply_path_to_terrains(road, &settings, &name);
        }
        unkept
    }

    /// Deletes `id` when it changes roads that shape terrain (a road, its
    /// Spline, or one of its points), putting their ground back, as one
    /// undo step. False (nothing done) when it changes no such road.
    pub(super) fn delete_with_ground(&mut self, id: InstanceId) -> bool {
        let paths = self.roads_changed_by(id);
        if paths.is_empty() {
            return false;
        }
        let was = self.laid_ground(&paths);
        if was.is_empty() {
            return false;
        }
        let Some(name) = self.editable_name(id, "delete") else {
            return true;
        };
        let before = self.world.clone();
        if let Err(err) = history::put(&mut self.world, id, None) {
            self.output.error(format!("Could not do that: {err}"));
            return true;
        }
        if self.put_ground_back(&was) {
            self.output.info(tr_args(
                "The ground {name} was laid on wasn't kept (it was drawn before the editor kept \
                 it), so its banks were smoothed into the land round it. Undo puts them back.",
                &[("name", &name)],
            ));
        }
        self.history
            .record_world(&mut self.world, format!("Delete {name}"), before);
        self.forget_selection_outside_tree();
        true
    }

    /// A press on `point`: when it's a road's, the drag that may follow is
    /// held as one step with the road's ground (on terrain), its shape
    /// checked as it goes.
    pub(super) fn start_road_drag(&mut self, point: InstanceId) {
        // A move by the arrow keys under way is its own step first.
        self.finish_point_nudge();
        self.road_drag = None;
        self.viewport.road_reshaping = None;
        let paths = self.roads_changed_by(point);
        if paths.is_empty()
            || self.world.get(point).map(|p| p.class()) != Some(ClassName::SplinePoint)
        {
            return;
        }
        let laid = self.laid_ground(&paths);
        let check = super::road_reshape::ReshapeCheck::of(&self.world, paths[0]);
        let raise = self
            .point_over_ground(paths[0], point)
            .filter(|raise| raise.abs() > axcenity_procedural::elevation::ON_GROUND_WITHIN);
        self.road_drag = Some(RoadDrag {
            point,
            before: self.world.clone(),
            laid,
            check,
            raise,
        });
    }

    /// How high the road `path`'s `point` stands over the ground under it,
    /// as its `Automatic` height reads it (`paths::ground_under_points`),
    /// when its height isn't held on the ground.
    pub(super) fn point_over_ground(&self, path: InstanceId, point: InstanceId) -> Option<f32> {
        use axcenity_core::spline::Elevation;
        use axcenity_procedural::paths;
        if Elevation::of(&self.world, point) == Elevation::Ground {
            return None;
        }
        let settings = self.world.get(path).and_then(PathSettings::of)?;
        let spline = paths::spline_of(&self.world, path)?;
        let y = self.world.get(point)?.property("Position")?.as_vector3()?.y;
        let ground = paths::ground_under_points(&self.world, &settings, spline)
            .into_iter()
            .find(|(id, _)| *id == point)?
            .1?;
        Some(y - ground)
    }

    /// Lifts `point` to about height `y` within a held road drag (its
    /// height handle dragged), on a whole road Step over the ground under
    /// it as Page Up's are; a point held on the ground becomes Automatic.
    /// False when there's no drag for it.
    pub(super) fn lift_road_point(&mut self, point: InstanceId, y: f32) -> bool {
        use axcenity_core::spline::Elevation;
        let Some(drag) = self.road_drag.as_mut().filter(|drag| drag.point == point) else {
            return false;
        };
        // From here on it stays at the height it's lifted to.
        drag.raise = None;
        let Some(path) = self.roads_changed_by(point).first().copied() else {
            return false;
        };
        let Some(at) = self
            .world
            .get(point)
            .and_then(|p| p.property("Position"))
            .and_then(Value::as_vector3)
        else {
            return false;
        };
        if Elevation::of(&self.world, point) == Elevation::Ground {
            let _ = self.world.set_property(
                point,
                "Elevation",
                super::point_keys::elevation_value(Elevation::Automatic),
            );
        }
        let Some(over) = self.point_over_ground(path, point) else {
            return false;
        };
        let ground = f64::from(at.y - over);
        let step = self.road_draw.raise_step.max(0.01);
        let most = super::road_panel::RAISE_MOST;
        let raise = ((f64::from(y) - ground) / step).round() * step;
        let to_y = ground + raise.clamp(-most, most);
        let to = Vector3::new(at.x, ((to_y * 1000.0).round() / 1000.0) as f32 + 0.0, at.z);
        let _ = self
            .world
            .set_property(point, "Position", Value::Vector3(to));
        self.viewport.road_reshaping = self
            .road_drag
            .as_ref()
            .and_then(|drag| drag.check.as_ref()?.reshaping(&self.world, point));
        true
    }

    /// The up and down handle on the selected road point, or the one being
    /// dragged, and how high it is over the ground, for the Scene view.
    pub(super) fn road_lift_handle(&self) -> Option<crate::viewport::road::LiftHandle> {
        use axcenity_core::ClassName;
        // The Move, Resize and Turn tools have handles of their own over
        // the point (Move's up arrow lifts it), so no knob takes their
        // clicks.
        if self.playing()
            || matches!(
                self.tool,
                crate::gizmo::Tool::Move
                    | crate::gizmo::Tool::Scale
                    | crate::gizmo::Tool::Rotate
                    | crate::gizmo::Tool::Transform
            )
        {
            return None;
        }
        let point = match &self.road_drag {
            Some(drag) => drag.point,
            None => self.selected.filter(|&id| {
                self.world.get(id).map(|i| i.class()) == Some(ClassName::SplinePoint)
            })?,
        };
        let path = self.roads_changed_by(point).first().copied()?;
        let at = self.world.get(point)?.property("Position")?.as_vector3()?;
        let over = self
            .point_over_ground(path, point)
            .map(|over| (f64::from(over) * 100.0).round() / 100.0)
            .unwrap_or(0.0);
        Some(crate::viewport::road::LiftHandle {
            point,
            at: Vec3::new(at.x, at.y, at.z),
            label: crate::viewport::road::raise_text(over),
        })
    }

    /// Moves `point` to `to` within a held road drag. False when there's
    /// none for it (moved as any point is).
    pub(super) fn drag_road_point(&mut self, point: InstanceId, to: Vector3) -> bool {
        if self
            .road_drag
            .as_ref()
            .is_none_or(|drag| drag.point != point)
        {
            return false;
        }
        let _ = self
            .world
            .set_property(point, "Position", Value::Vector3(to));
        // Raised, it keeps its height over the ground it's dragged over.
        let raised = self.road_drag.as_ref().and_then(|drag| drag.raise);
        if let Some(raise) = raised
            && let Some(path) = self.roads_changed_by(point).first().copied()
            && let Some(over) = self.point_over_ground(path, point)
        {
            let y = to.y - over + raise;
            let to = Vector3::new(to.x, (y * 1000.0).round() / 1000.0 + 0.0, to.z);
            let _ = self
                .world
                .set_property(point, "Position", Value::Vector3(to));
        }
        self.viewport.road_reshaping = self
            .road_drag
            .as_ref()
            .and_then(|drag| drag.check.as_ref()?.reshaping(&self.world, point));
        true
    }

    /// The held drag of `point` was let go: its road's old ground goes back
    /// and the road lays its new ground, all one step with the move.
    pub(super) fn end_road_drag(&mut self, point: InstanceId) {
        let Some(drag) = self.road_drag.take() else {
            return;
        };
        if drag.point != point {
            return;
        }
        // A shape that can't be built: the point goes back, no step.
        if self
            .viewport
            .road_reshaping
            .take()
            .is_some_and(|reshaping| reshaping.blocked.is_some())
        {
            self.world = drag.before;
            return;
        }
        self.put_ground_back(&drag.laid);
        let name = self
            .world
            .get(point)
            .map(|p| p.name().to_owned())
            .unwrap_or_default();
        self.history
            .record_world(&mut self.world, format!("Move {name}"), drag.before);
    }
}
