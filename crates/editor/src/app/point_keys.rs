//! The arrow keys move the selected Spline point, or the ends of the
//! selected stretches (`road_segments.rs`), one move step at a time
//! (Paul 2026-12-25: points and segments movable with the arrows without
//! breaking the road; the shared tool rules 11 and 13). Up and Down go
//! along the world axis nearest the way the camera looks, Left and Right
//! across it, and Page Up and Page Down raise and lower them. The step is
//! the toolbar's move step, or 1 unit with move snapping off.
//!
//! Presses close together are one move, one undo step ("Move Point2"),
//! with the road's old ground put back and its new ground laid when the
//! keys stop. A press that would give a road a shape that can't be built
//! (`road_reshape.rs`) isn't made, and a toast says why.

use std::time::{Duration, Instant};

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;

use super::EditorApp;
use super::road_ground::LaidGround;
use super::road_reshape::ReshapeCheck;

/// How long after the last press a run of presses is one move.
pub(super) const SETTLE: Duration = Duration::from_millis(600);

/// A move by keys still taking presses.
pub(super) struct PointNudge {
    points: Vec<InstanceId>,
    before: World,
    laid: LaidGround,
    check: Option<ReshapeCheck>,
    last: Instant,
}

/// Which way a key moves the points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nudge {
    Ahead,
    Back,
    Left,
    Right,
    Up,
    Down,
}

impl Nudge {
    /// The way it moves, one unit long, for a camera looking `forward`:
    /// ahead and across along the world axes nearest it.
    pub(super) fn way(self, forward: Vec3) -> Vec3 {
        let ahead = if forward.x.abs() > forward.z.abs() {
            Vec3::new(forward.x.signum(), 0.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, if forward.z < 0.0 { -1.0 } else { 1.0 })
        };
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        match self {
            Nudge::Ahead => ahead,
            Nudge::Back => -ahead,
            Nudge::Right => right,
            Nudge::Left => -right,
            Nudge::Up => Vec3::Y,
            Nudge::Down => -Vec3::Y,
        }
    }
}

/// The points the keys move: the ends of the selected stretches, or the
/// selected point.
fn nudged_points(
    world: &World,
    selected: Option<InstanceId>,
    segments: &[InstanceId],
) -> Vec<InstanceId> {
    let mut points = Vec::new();
    for &start in segments {
        if let Some((a, b)) = crate::splines::stretch_ends(world, start) {
            for id in [a, b] {
                if !points.contains(&id) {
                    points.push(id);
                }
            }
        }
    }
    if points.is_empty()
        && let Some(id) = selected
        && world.get(id).map(|p| p.class()) == Some(ClassName::SplinePoint)
    {
        points.push(id);
    }
    points
}

impl EditorApp {
    /// Whether the arrow keys would move something now.
    pub(super) fn has_points_to_nudge(&self) -> bool {
        // While a road is being drawn the keys belong to the Draw Road
        // tool (Page Up/Down lift its next point).
        !self.playing()
            && self.road_tool.is_none()
            && !nudged_points(
                &self.world,
                self.selected,
                &self.live_segments(self.spline_editing()),
            )
            .is_empty()
    }

    /// Moves the points the keys move one step `nudge`, as part of the
    /// move by keys under way or a new one.
    pub(super) fn nudge_points(&mut self, nudge: Nudge) {
        let points = nudged_points(
            &self.world,
            self.selected,
            &self.live_segments(self.spline_editing()),
        );
        let Some(&first) = points.first() else {
            return;
        };
        if self
            .point_nudge
            .as_ref()
            .is_some_and(|run| run.points != points)
        {
            self.finish_point_nudge();
        }
        if self.point_nudge.is_none() {
            let paths = self.roads_changed_by(first);
            self.point_nudge = Some(PointNudge {
                laid: self.laid_ground(&paths),
                check: paths
                    .first()
                    .and_then(|&path| ReshapeCheck::of(&self.world, path)),
                before: self.world.clone(),
                points: points.clone(),
                last: Instant::now(),
            });
        }
        let step = if self.snap.move_on && self.snap.move_step > 0.0 {
            self.snap.move_step
        } else {
            1.0
        };
        let by = nudge.way(self.viewport.fly_camera().forward()) * step;
        let was: Vec<(InstanceId, Vector3)> = points
            .iter()
            .filter_map(|&id| {
                let at = self.world.get(id)?.property("Position")?.as_vector3()?;
                Some((id, at))
            })
            .collect();
        for &(id, at) in &was {
            let to = Vector3::new(at.x + by.x, at.y + by.y, at.z + by.z);
            let _ = self.world.set_property(id, "Position", Value::Vector3(to));
        }
        let Some(run) = self.point_nudge.as_mut() else {
            return;
        };
        run.last = Instant::now();
        if let Some(problem) = run
            .check
            .as_ref()
            .and_then(|check| check.problem(&self.world))
        {
            for &(id, at) in &was {
                let _ = self.world.set_property(id, "Position", Value::Vector3(at));
            }
            self.toasts.error(format!(
                "{}: {}",
                axcenity_locale::tr("Can't move the point there"),
                problem.text()
            ));
        }
    }

    /// Ends the move by keys under way, if any: the road's old ground goes
    /// back and it lays its new ground, one undo step with the move.
    pub(super) fn finish_point_nudge(&mut self) {
        let Some(run) = self.point_nudge.take() else {
            return;
        };
        self.put_ground_back(&run.laid);
        let label = match run.points.as_slice() {
            [one] => format!(
                "Move {}",
                self.world
                    .get(*one)
                    .map(|p| p.name().to_owned())
                    .unwrap_or_default()
            ),
            many => format!("Move {} points", many.len()),
        };
        self.history
            .record_world(&mut self.world, label, run.before);
    }

    /// Ends the move by keys once the keys have been still a moment.
    pub(super) fn settle_point_nudge(&mut self, ctx: &eframe::egui::Context) {
        let Some(last) = self.point_nudge.as_ref().map(|run| run.last) else {
            return;
        };
        let still = last.elapsed();
        if still >= SETTLE {
            self.finish_point_nudge();
        } else {
            ctx.request_repaint_after(SETTLE - still);
        }
    }
}
