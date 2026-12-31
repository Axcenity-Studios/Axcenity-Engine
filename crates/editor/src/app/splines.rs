//! Editing Splines (Phase 73): Insert > Spline, and what the viewport's
//! point editing does to them (`viewport::SplineAction`). Every edit is one
//! undo step: a point's drag, an added point, a deleted one (Delete goes
//! through `delete_selected`, as anything selected does). Deleting a road
//! takes its Spline and points with it ([`EditorApp::delete_target`]).

use super::*;
use crate::viewport::SplineAction;
use axcenity_render::glam::Vec3;

impl EditorApp {
    /// The Spline whose points are edited in the Scene view: the selected
    /// one, or the one a selected SplinePoint is in. None during Play.
    pub(super) fn spline_editing(&self) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        let selected = self.selected?;
        match self.world.get(selected)?.class() {
            ClassName::Spline => Some(selected),
            ClassName::SplinePoint => crate::splines::spline_of(&self.world, selected),
            // A road clicked in the Scene view shows its points too.
            ClassName::TerrainPath => self.road_spline(selected),
            _ => None,
        }
    }

    /// The Spline `path` (a TerrainPath) lays its road along, if it's in one.
    fn road_spline(&self, path: InstanceId) -> Option<InstanceId> {
        let spline = self.world.get(path)?.parent()?;
        (self.world.get(spline)?.class() == ClassName::Spline).then_some(spline)
    }

    /// What deleting `id` deletes, so nothing of a road is left behind:
    /// a road (its TerrainPath) takes its Spline and points with it when
    /// the Spline holds nothing else, and so does a road's point when the
    /// road would be left with fewer than two. Anything else is itself.
    pub(super) fn delete_target(&self, id: InstanceId) -> InstanceId {
        let Some(instance) = self.world.get(id) else {
            return id;
        };
        let spline = match instance.class() {
            ClassName::TerrainPath => self.road_spline(id),
            ClassName::SplinePoint => crate::splines::spline_of(&self.world, id),
            _ => None,
        };
        let Some(spline) = spline.and_then(|s| self.world.get(s).map(|i| (s, i))) else {
            return id;
        };
        let (spline_id, spline) = spline;
        let classes: Vec<ClassName> = spline
            .children()
            .iter()
            .filter_map(|&child| self.world.get(child).map(|c| c.class()))
            .collect();
        let points = classes
            .iter()
            .filter(|&&class| class == ClassName::SplinePoint)
            .count();
        let paths = classes
            .iter()
            .filter(|&&class| class == ClassName::TerrainPath)
            .count();
        let only_a_road = paths == 1 && points + paths == classes.len();
        let whole = match instance.class() {
            ClassName::TerrainPath => only_a_road,
            _ => paths > 0 && only_a_road && points <= 2,
        };
        if whole { spline_id } else { id }
    }

    /// Does what the mouse did to a Spline in the viewport.
    pub(super) fn spline_action(&mut self, action: SplineAction) {
        if self.playing() {
            return;
        }
        match action {
            SplineAction::Edit(spline) => {
                self.spline_segments.clear();
                // A road's line picks the road: its settings first, the
                // line's below them (`chrome/panes.rs`).
                let road = self.world.get(spline).and_then(|line| {
                    line.children().iter().copied().find(|&child| {
                        self.world
                            .get(child)
                            .is_some_and(|c| c.class() == ClassName::TerrainPath)
                    })
                });
                self.select_from_viewport(Some(road.unwrap_or(spline)));
            }
            SplineAction::Pick(point) => {
                self.spline_segments.clear();
                self.select_from_viewport(Some(point));
                self.start_road_drag(point);
            }
            SplineAction::Move { point, to } => self.move_spline_point(point, to),
            SplineAction::Add { after, at } => self.add_spline_point(after, at),
            SplineAction::Segment { start, add } => self.pick_segment(start, add),
            SplineAction::Straighten(straight) => self.straighten_segments(straight),
            SplineAction::Break => self.break_segments(),
            SplineAction::FinishRoute => {
                if let Some(ends) = self.route_offer() {
                    self.preview_route(ends);
                }
            }
            SplineAction::BuildRoute => self.build_route(),
            SplineAction::CancelRoute => self.cancel_route(),
            SplineAction::JoinTracks => {
                if let Some(join) = self.track_join_offer() {
                    self.join_track_pair(join);
                }
            }
            SplineAction::OnStretch { start, act } => {
                let editing = crate::splines::spline_of(&self.world, start);
                if !self.live_segments(editing).contains(&start) {
                    self.pick_segment(start, false);
                }
                match act {
                    crate::viewport::StretchAct::Straight(straight) => {
                        self.straighten_segments(straight)
                    }
                    crate::viewport::StretchAct::Break => self.break_segments(),
                }
            }
            SplineAction::Lift { point, y } => {
                self.lift_road_point(point, y);
            }
            SplineAction::Moved(point) => {
                let kept = self.end_road_drag(point);
                // A road's point that was dragged gives the road itself
                // (its TerrainPath) back the selection, so its kinds and
                // settings stay in Properties and Delete takes the whole
                // road, line and points. A point only clicked, or one that
                // went back, stays selected.
                if kept && let Some(&road) = self.roads_changed_by(point).first() {
                    self.select_from_viewport(Some(road));
                }
            }
        }
    }

    /// Puts `point` at `to`, merged into one step while the drag lasts.
    pub(super) fn move_spline_point(&mut self, point: InstanceId, to: Vec3) {
        let Some(name) = self.world.get(point).map(|i| i.name().to_owned()) else {
            return;
        };
        let at = Vector3::new(tidy(to.x), tidy(to.y), tidy(to.z));
        // A road's point on terrain: one step with its ground, at let go.
        if self.drag_road_point(point, at) {
            return;
        }
        self.change(
            point,
            Field::Property("Position"),
            format!("Move {name}"),
            vec![Edit::Property(
                "Position",
                Value::Vector3(Vector3::new(tidy(to.x), tidy(to.y), tidy(to.z))),
            )],
        );
    }

    /// Adds a SplinePoint at `at` just after `after` in its Spline, as one
    /// undo step, and selects it.
    pub(super) fn add_spline_point(&mut self, after: InstanceId, at: Vec3) {
        let Some(spline) = crate::splines::spline_of(&self.world, after) else {
            return;
        };
        let Some(index) = self
            .world
            .get(spline)
            .and_then(|s| s.children().iter().position(|&id| id == after))
        else {
            return;
        };
        let mode = self
            .world
            .get(after)
            .and_then(|i| i.property("TangentMode"))
            .cloned();
        let position = Vector3::new(tidy(at.x), tidy(at.y), tidy(at.z));
        let id = new_point(&mut self.world, spline, position);
        if let Some(mode) = mode {
            let _ = self.world.set_property(id, "TangentMode", mode);
        }
        let place = Place {
            parent: spline,
            index: index + 1,
        };
        if history::put(&mut self.world, id, Some(place)).is_ok() {
            let moves = vec![Move {
                id,
                before: None,
                after: Some(place),
            }];
            self.history
                .record_tree(&mut self.world, "Add Spline Point".to_owned(), moves);
            self.select_from_viewport(Some(id));
        }
    }

    /// Insert > Spline: a Spline in the Workspace with two points either
    /// side of the camera's focus point, as one undo step. It's selected,
    /// so its points can be dragged at once.
    pub(super) fn insert_spline(&mut self) {
        let focus = self.insert_position();
        let workspace = self.world.workspace();
        let spline = self
            .world
            .create(ClassName::Spline)
            .expect("a Spline can be made");
        let name = tree::unique_name(&self.world, workspace, "Spline");
        self.world.set_name(spline, name).expect("just made");
        for dx in [-8.0, 8.0] {
            let point = new_point(
                &mut self.world,
                spline,
                Vector3::new(focus.x + dx, focus.y, focus.z),
            );
            let _ = self.world.set_parent(point, Some(spline));
        }
        let index = self.world.get(workspace).map_or(0, |w| w.children().len());
        let place = Place {
            parent: workspace,
            index,
        };
        if history::put(&mut self.world, spline, Some(place)).is_ok() {
            let moves = vec![Move {
                id: spline,
                before: None,
                after: Some(place),
            }];
            self.history
                .record_tree(&mut self.world, "Insert Spline".to_owned(), moves);
            self.select_from_viewport(Some(spline));
        }
    }
}

/// A new SplinePoint at `position`, named for its place in `spline`, with
/// no parent yet.
pub(super) fn new_point(world: &mut World, spline: InstanceId, position: Vector3) -> InstanceId {
    let id = world
        .create(ClassName::SplinePoint)
        .expect("a SplinePoint can be made");
    let name = tree::unique_name(world, spline, "Point");
    world.set_name(id, name).expect("just made");
    let _ = world.set_property(id, "Position", Value::Vector3(position));
    id
}

/// Rounded to 3 decimals so the numbers stay tidy; `+ 0.0` turns -0 into 0.
fn tidy(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0 + 0.0
}
