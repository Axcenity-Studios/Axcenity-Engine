//! The arrow keys move the selected Spline point, or the ends of the
//! selected stretches (`road_segments.rs`), one move step at a time
//! (Paul 2026-12-25: points and segments movable with the arrows without
//! breaking the road; the shared tool rules 11 and 13). Up and Down go
//! along the world axis nearest the way the camera looks, Left and Right
//! across it, and Page Up and Page Down raise and lower them. The step is
//! the toolbar's move step, or 1 unit with move snapping off. A road's
//! points rise and fall as the next point does while drawing: by the
//! Roads panel's Step (1 m; five with Shift), on whole steps over the
//! ground under them, a point on the ground becoming `Automatic` so the
//! road there turns into a bridge or a tunnel; a note says how high it is.
//!
//! Presses close together are one move, one undo step ("Move Point2"),
//! with the road's old ground put back and its new ground laid when the
//! keys stop. A press that would give a road a shape that can't be built
//! (`road_reshape.rs`) isn't made, and a toast says why.

use std::time::{Duration, Instant};

use axcenity_core::spline::Elevation;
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
    /// Moved by the Move, Resize or Turn handles: the run ends when the
    /// mouse is let go, not when it's been still a moment.
    held: bool,
}

/// One point a key press moves: from `at` to `to`, its `Elevation` from
/// `was` to `elevation`, and for a road's point, how far over (or under)
/// the ground it ends.
struct Raised {
    id: InstanceId,
    at: Vector3,
    to: Vector3,
    elevation: Elevation,
    was: Elevation,
    over: Option<f64>,
}

/// `elevation` as a SplinePoint's `Elevation` property.
pub(super) fn elevation_value(elevation: Elevation) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "RoadElevation".to_owned(),
        item: elevation.name().to_owned(),
    })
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
    /// The world from before the arrow keys' move under way, if any.
    pub(super) fn point_nudge_before(&mut self) -> Option<&mut World> {
        self.point_nudge.as_mut().map(|nudge| &mut nudge.before)
    }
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
    #[cfg(test)]
    pub(super) fn nudge_points(&mut self, nudge: Nudge) {
        self.nudge_points_by(nudge, false);
    }

    /// [`nudge_points`](Self::nudge_points), five road steps up or down
    /// with `shift` (Page Up or Down held with Shift).
    pub(super) fn nudge_points_by(&mut self, nudge: Nudge, shift: bool) {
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
            .is_some_and(|run| run.held || run.points != points)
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
                held: false,
            });
        }
        let step = if self.snap.move_on && self.snap.move_step > 0.0 {
            self.snap.move_step
        } else {
            1.0
        };
        let by = nudge.way(self.viewport.fly_camera().forward()) * step;
        // Up or down, a road's points go by its own Step, over the ground.
        let road = matches!(nudge, Nudge::Up | Nudge::Down)
            .then(|| self.roads_changed_by(first).first().copied())
            .flatten();
        let moves: Vec<Raised> = match road {
            Some(path) => {
                let presses = if shift {
                    crate::viewport::road::RAISE_SHIFT_STEPS
                } else {
                    1.0
                };
                let steps = if nudge == Nudge::Up {
                    presses
                } else {
                    -presses
                };
                self.raised_road_points(path, &points, steps)
            }
            None => points
                .iter()
                .filter_map(|&id| {
                    let at = self.world.get(id)?.property("Position")?.as_vector3()?;
                    let elevation = Elevation::of(&self.world, id);
                    Some(Raised {
                        id,
                        at,
                        to: Vector3::new(at.x + by.x, at.y + by.y, at.z + by.z),
                        elevation,
                        was: elevation,
                        over: None,
                    })
                })
                .collect(),
        };
        for raised in &moves {
            let _ = self
                .world
                .set_property(raised.id, "Position", Value::Vector3(raised.to));
            if raised.elevation != raised.was {
                let _ = self.world.set_property(
                    raised.id,
                    "Elevation",
                    elevation_value(raised.elevation),
                );
            }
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
            for raised in &moves {
                let _ = self
                    .world
                    .set_property(raised.id, "Position", Value::Vector3(raised.at));
                if raised.elevation != raised.was {
                    let _ = self.world.set_property(
                        raised.id,
                        "Elevation",
                        elevation_value(raised.was),
                    );
                }
            }
            self.toasts.error(format!(
                "{}: {}",
                axcenity_locale::tr("Can't move the point there"),
                problem.text()
            ));
            return;
        }
        // How high a road's point is now.
        if let Some(over) = moves.first().and_then(|raised| raised.over) {
            let what = match moves.as_slice() {
                [one] => self
                    .world
                    .get(one.id)
                    .map(|p| p.name().to_owned())
                    .unwrap_or_default(),
                many => axcenity_locale::tr_args(
                    "{count} points",
                    &[("count", &many.len().to_string())],
                ),
            };
            self.toasts.success_replacing(format!(
                "{what}: {}",
                crate::viewport::road::raise_text(over)
            ));
        }
    }

    /// Where Page Up or Down (`steps` presses, down below 0) puts each of
    /// `points` of the road `path`: on whole Steps of the Roads panel over
    /// the ground under it (as the next point while drawing). A point on
    /// the ground (`Ground`, whose height means nothing) starts from the
    /// ground and becomes `Automatic`; any other keeps its `Elevation`.
    fn raised_road_points(
        &self,
        path: InstanceId,
        points: &[InstanceId],
        steps: f64,
    ) -> Vec<Raised> {
        use axcenity_procedural::paths;
        let Some(settings) = self.world.get(path).and_then(paths::PathSettings::of) else {
            return Vec::new();
        };
        let Some(spline) = paths::spline_of(&self.world, path) else {
            return Vec::new();
        };
        let under = paths::ground_under_points(&self.world, &settings, spline);
        let step = self.road_draw.raise_step.max(0.01);
        points
            .iter()
            .filter_map(|&id| {
                let at = self.world.get(id)?.property("Position")?.as_vector3()?;
                let was = Elevation::of(&self.world, id);
                let ground = under
                    .iter()
                    .find(|(point, _)| *point == id)
                    .and_then(|(_, g)| *g)
                    .unwrap_or(at.y);
                let raise = if was == Elevation::Ground {
                    0.0
                } else {
                    f64::from(at.y - ground)
                };
                let most = super::road_panel::RAISE_MOST;
                let over = (((raise / step).round() + steps) * step).clamp(-most, most);
                let over = if over.abs() < step * 0.01 { 0.0 } else { over };
                Some(Raised {
                    id,
                    at,
                    to: Vector3::new(at.x, ground + over as f32, at.z),
                    elevation: if was == Elevation::Ground {
                        Elevation::Automatic
                    } else {
                        was
                    },
                    was,
                    over: Some(over),
                })
            })
            .collect()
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
        let Some(last) = self
            .point_nudge
            .as_ref()
            .filter(|run| !run.held)
            .map(|run| run.last)
        else {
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

impl EditorApp {
    /// A drag of the Move, Resize or Turn handles that moves only Spline
    /// points: the points go where the handles say, and a road's ground
    /// waits for the let go ([`Self::let_go_point_handles`]), so the whole
    /// drag is one undo step with the ground, as a drag of a point is.
    /// `false` when the drag moves anything else, to be done as any other.
    pub(super) fn drag_point_handles(&mut self, parts: &crate::gizmo::PartValues) -> bool {
        let points: Vec<InstanceId> = parts.iter().map(|(id, _)| *id).collect();
        let all_points = !points.is_empty()
            && points.iter().all(|&id| {
                self.world.get(id).map(|point| point.class()) == Some(ClassName::SplinePoint)
            });
        if !all_points {
            return false;
        }
        if self
            .point_nudge
            .as_ref()
            .is_some_and(|run| !run.held || run.points != points)
        {
            self.finish_point_nudge();
        }
        if self.point_nudge.is_none() {
            let mut paths: Vec<InstanceId> = Vec::new();
            for &point in &points {
                for path in self.roads_changed_by(point) {
                    if !paths.contains(&path) {
                        paths.push(path);
                    }
                }
            }
            self.point_nudge = Some(PointNudge {
                laid: self.laid_ground(&paths),
                check: None,
                before: self.world.clone(),
                points: points.clone(),
                last: Instant::now(),
                held: true,
            });
        }
        for (id, values) in parts {
            for (name, value) in values {
                if *name != "Position" {
                    continue;
                }
                let _ = self.world.set_property(*id, name, value.clone());
                // Raised or lowered by the up arrow, a road's point on the
                // ground takes its height from where it is now, as the
                // height knob does.
                let was_y = self
                    .point_nudge
                    .as_ref()
                    .and_then(|run| run.before.get(*id)?.property("Position")?.as_vector3());
                let moved_up = match (was_y, value.as_vector3()) {
                    (Some(was), Some(now)) => (now.y - was.y).abs() > 1e-3,
                    _ => false,
                };
                if moved_up
                    && Elevation::of(&self.world, *id) == Elevation::Ground
                    && !self.roads_changed_by(*id).is_empty()
                {
                    let _ = self.world.set_property(
                        *id,
                        "Elevation",
                        elevation_value(Elevation::Automatic),
                    );
                }
            }
        }
        if let Some(run) = self.point_nudge.as_mut() {
            run.last = Instant::now();
        }
        true
    }

    /// The handles were let go: the points' move ends, the road's old
    /// ground goes back and it lays its new one, as one undo step.
    pub(super) fn let_go_point_handles(&mut self) {
        if self.point_nudge.as_ref().is_some_and(|run| run.held) {
            self.finish_point_nudge();
        }
    }

    /// Escape stopped the handles: the points go back where they were,
    /// with nothing to undo.
    pub(super) fn cancel_point_handles(&mut self) -> bool {
        if !self.point_nudge.as_ref().is_some_and(|run| run.held) {
            return false;
        }
        if let Some(run) = self.point_nudge.take() {
            self.world = run.before;
        }
        true
    }
}
