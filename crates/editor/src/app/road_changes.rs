//! The ground a road lays when it changes rather than goes away: made
//! another kind, a setting changed in Properties (narrower, another
//! surface), or a point's height or place typed there. The old ground
//! goes back and the new is laid, in the same undo step as the change, as
//! a dragged point's does (`road_ground.rs`). A change Properties makes
//! over several frames (typing, a slider held) is one run: the ground
//! waits till it has been still a moment and the mouse is up, so the
//! typing doesn't lag (2026-12-30).

use std::time::Instant;

use axcenity_procedural::paths::PathSettings;

use super::point_keys::SETTLE;
use super::road_ground::LaidGround;
use super::*;

/// A run of Properties changes to roads, waiting to settle.
pub(super) struct RoadEdit {
    paths: Vec<InstanceId>,
    laid: LaidGround,
    before: World,
    label: String,
    last: Instant,
}

/// What a Properties change to roads needs from before it: the world,
/// and the roads' settings, to tell whether it changed their ground.
pub(super) struct RoadEditStart {
    paths: Vec<InstanceId>,
    settings: Vec<Option<PathSettings>>,
    /// The world before it, unless a run for the same roads goes on.
    before: Option<World>,
    /// A point or Spline changed (not a TerrainPath's setting): its
    /// line moves.
    reshapes: bool,
}

impl EditorApp {
    /// Before a Properties change (`label`) to `ids`: what's needed to
    /// tell after it whether it changed the ground roads lay. None when
    /// `ids` change no road.
    pub(super) fn road_edit_start(
        &mut self,
        ids: &[InstanceId],
        label: &str,
    ) -> Option<RoadEditStart> {
        let paths = self.roads_of(ids);
        if paths.is_empty() {
            self.finish_road_edit();
            return None;
        }
        let same = self
            .road_edit
            .as_ref()
            .is_some_and(|run| run.paths == paths && run.label == label);
        if !same {
            self.finish_road_edit();
        }
        let reshapes = ids.iter().any(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() != ClassName::TerrainPath)
        });
        Some(RoadEditStart {
            settings: self.settings_of(&paths),
            before: (!same).then(|| self.world.clone()),
            paths,
            reshapes,
        })
    }

    /// After the change `start` was taken before: a change to the roads'
    /// ground goes on with (or starts) the run, whose step is recorded when
    /// it settles; true then. False for one that leaves their ground as it
    /// was (a lane line, a colour), to be recorded as any other.
    pub(super) fn road_edit_made(&mut self, start: RoadEditStart, label: &str) -> bool {
        let now = Instant::now();
        if let Some(run) = &mut self.road_edit {
            run.last = now;
            return true;
        }
        let now_settings = self.settings_of(&start.paths);
        let changes_ground = start.reshapes
            || now_settings.len() != start.settings.len()
            || now_settings
                .iter()
                .zip(&start.settings)
                .any(|(now, was)| match (now, was) {
                    (Some(now), Some(was)) => !same_ground(now, was),
                    (now, was) => now.is_some() != was.is_some(),
                });
        let Some(before) = start.before.filter(|_| changes_ground) else {
            return false;
        };
        self.road_edit = Some(RoadEdit {
            laid: super::road_ground::laid_ground_in(&before, &start.paths),
            paths: start.paths,
            before,
            label: label.to_owned(),
            last: now,
        });
        true
    }

    fn settings_of(&self, paths: &[InstanceId]) -> Vec<Option<PathSettings>> {
        paths
            .iter()
            .map(|&path| self.world.get(path).and_then(PathSettings::of))
            .collect()
    }

    /// The roads changing `ids` changes: TerrainPaths themselves, or the
    /// roads of Splines and SplinePoints.
    pub(super) fn roads_of(&self, ids: &[InstanceId]) -> Vec<InstanceId> {
        let mut paths = Vec::new();
        for &id in ids {
            for path in self.roads_changed_by(id) {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
        }
        paths
    }

    /// Ends the run of road changes: where they change the ground the
    /// roads lay, the old goes back and the new is laid, and it's all one
    /// undo step.
    pub(super) fn finish_road_edit(&mut self) {
        let Some(run) = self.road_edit.take() else {
            return;
        };
        self.lay_changed_ground(&run.laid);
        self.history
            .record_world(&mut self.world, run.label, run.before);
    }

    /// Ends the run of road changes once it's been still a moment and the
    /// mouse is up (a slider held still is still being dragged).
    pub(super) fn settle_road_edit(&mut self, ctx: &egui::Context) {
        let Some(last) = self.road_edit.as_ref().map(|run| run.last) else {
            return;
        };
        let held = ctx.input(|input| input.pointer.any_down());
        let still = last.elapsed();
        if still >= SETTLE && !held {
            self.finish_road_edit();
        } else {
            ctx.request_repaint_after(SETTLE.saturating_sub(still).max(SETTLE / 4));
        }
    }

    /// The ground `laid` put back and the roads laid again, where the
    /// roads it's of lay other ground now (another line, width or kind).
    /// Only ground a road's Apply laid: a TerrainPath never applied stays
    /// so, for its Apply button. No undo step of its own.
    pub(super) fn lay_changed_ground(&mut self, laid: &LaidGround) {
        if laid.was_laid(&self.world) && self.laid_ground(laid.paths()) != *laid {
            self.put_ground_back(laid);
        }
    }
}

/// Whether a road with settings `a` lays the same ground as with `b`: they
/// differ at most in how it looks on top (its markings, wear, what stands
/// on it), which its Apply doesn't read.
fn same_ground(a: &PathSettings, b: &PathSettings) -> bool {
    let mut b = b.clone();
    b.line_marks.clone_from(&a.line_marks);
    b.center_line = a.center_line;
    b.center_color = a.center_color;
    b.edge_lines = a.edge_lines;
    b.wear = a.wear;
    b.tire_wear = a.tire_wear;
    b.crosswalks = a.crosswalks;
    b.stop_lines = a.stop_lines;
    b.manholes = a.manholes;
    b.storm_drains = a.storm_drains;
    b.bike_lane_green = a.bike_lane_green;
    b.parking_lanes = a.parking_lanes;
    b.bike_lane_junctions = a.bike_lane_junctions;
    b.rail_rust = a.rail_rust;
    b.station_name.clone_from(&a.station_name);
    b.station_style = a.station_style;
    b.platform_canopy = a.platform_canopy;
    b.street_tree = a.street_tree;
    b.strip_benches = a.strip_benches;
    b.railing_posts = a.railing_posts;
    b.surface_variant.clone_from(&a.surface_variant);
    b.buffer_stops = a.buffer_stops;
    *a == b
}
