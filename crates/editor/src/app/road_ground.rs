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
use axcenity_procedural::plan_index::LineBlocks;
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_terrain::Placement;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use super::*;

/// The ground some roads lay: on each terrain, each road's line and
/// settings, as they were before a change.
#[derive(Clone, Default, PartialEq)]
pub(super) struct LaidGround {
    /// On each terrain, each road's line, settings and how far from the
    /// line it changed the ground (its sloped sides too, raised).
    roads: Vec<(InstanceId, Vec<Vec3>, PathSettings, f32)>,
    /// The roads it's the ground of.
    paths: Vec<InstanceId>,
}

impl LaidGround {
    pub(super) fn is_empty(&self) -> bool {
        self.roads.is_empty()
    }

    /// The roads it's the ground of.
    pub(super) fn paths(&self) -> &[InstanceId] {
        &self.paths
    }

    /// Whether some of it was laid by a road's Apply, as `world`'s
    /// terrains keep it: not a TerrainPath that was never applied.
    pub(super) fn was_laid(&self, world: &World) -> bool {
        self.roads.iter().any(|(terrain, line, _, reach)| {
            let (Some(data), Some(placement)) = (
                world.terrain(*terrain),
                world.get(*terrain).and_then(Placement::of),
            ) else {
                return false;
            };
            let (size_x, _) = data.size();
            let blocks = LineBlocks::new(line);
            data.kept_ground().samples.keys().any(|&index| {
                let index = index as usize;
                let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
                let at = placement.to_world_xz(data, grid);
                !blocks.all_farther_than(at, *reach)
                    && axcenity_procedural::plan_index::nearest_on(line, &blocks, at)
                        .is_some_and(|(away, ..)| away <= *reach)
            })
        })
    }

    /// This ground (still being put back) and `other`'s, a later drag's,
    /// for drags put back as one. A road already here keeps the line it
    /// had here: the world still has the ground of that line, the later
    /// drag having been pressed before it was put back, and the line it
    /// saw in between never laid any.
    fn and(&self, other: &LaidGround) -> LaidGround {
        let mut both = self.clone();
        for road in &other.roads {
            if !self.roads.iter().any(|(path, ..)| *path == road.0) {
                both.roads.push(road.clone());
            }
        }
        for &path in &other.paths {
            if !both.paths.contains(&path) {
                both.paths.push(path);
            }
        }
        both
    }
}

/// The ground the worlds kept by World undo steps still need put back,
/// by step number: a let go drag joined to ground still being put back
/// keeps a world from before it without that ground (`before`), and a
/// step undone before its ground was in leaves its world after it without
/// it (`after`, for redo).
#[derive(Default)]
pub(super) struct Owed {
    before: HashMap<u64, LaidGround>,
    after: HashMap<u64, LaidGround>,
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
    /// How far over the ground its height handle lifted it, once it has.
    lifted: Option<f32>,
}

#[cfg(test)]
impl RoadDrag {
    /// The world from before the drag, for a test to move other points in
    /// as if they'd been there when it was pressed.
    pub(super) fn before_mut(&mut self) -> &mut World {
        &mut self.before
    }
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
        laid_ground_in(&self.world, paths)
    }

    /// Puts back the ground `was` laid where no road lays it now, then lays
    /// again every road that comes near it. No undo step of its own. True
    /// when some of it had nothing kept from before its road (one laid
    /// before the ground was kept) and was smoothed between its banks.
    pub(super) fn put_ground_back(&mut self, was: &LaidGround) -> bool {
        // Ground still being put back goes in first.
        self.finish_ground(true);
        let (unkept, warnings) =
            put_ground_back_in(&mut self.world, was, &mut |_, _| {}, &|| false);
        for warning in warnings {
            self.output.warning(warning);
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
        // Ground still being put back goes on meanwhile: this drag doesn't
        // wait for it, and its let go joins it (`end_road_drag`).
        // A move by the arrow keys under way is its own step first.
        self.finish_road_edit();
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
            .pressed_over_ground(paths[0], point)
            .unwrap_or_else(|| self.point_over_ground(paths[0], point))
            .filter(|raise| raise.abs() > axcenity_procedural::elevation::ON_GROUND_WITHIN);
        self.road_drag = Some(RoadDrag {
            point,
            before: self.world.clone(),
            laid,
            check,
            raise,
            lifted: None,
        });
    }

    /// The held road drag's line with `point` where the world has it now,
    /// for the Scene view: a bend too tight spreads along the road
    /// (`road_reshape.rs` `spread`), so the point can go where it's pulled.
    fn road_reshaping_spread(&mut self, point: InstanceId) {
        self.viewport.road_reshaping = match self.road_drag.as_ref() {
            Some(RoadDrag {
                check: Some(check),
                before,
                ..
            }) => check.spread(before, &mut self.world, point),
            _ => None,
        };
    }

    /// The farthest place from where `point` was pressed toward where it
    /// is now at which its road can still be built, its bend spread as far
    /// as it may be, found by halving; `None` when that's less than half a
    /// unit from where it started. Found, the world is left with the point
    /// there and that spread.
    fn farthest_fit(&mut self, drag: &RoadDrag, point: InstanceId) -> Option<Vector3> {
        let check = drag.check.as_ref()?;
        let at = |world: &World| world.get(point)?.property("Position")?.as_vector3();
        let (from, to) = (at(&drag.before)?, at(&self.world)?);
        let place = |t: f32| {
            Vector3::new(
                from.x + (to.x - from.x) * t,
                from.y + (to.y - from.y) * t,
                from.z + (to.z - from.z) * t,
            )
        };
        let (mut fits, mut blocked) = (0.0_f32, 1.0_f32);
        for _ in 0..10 {
            let middle = (fits + blocked) / 2.0;
            let _ = self
                .world
                .set_property(point, "Position", Value::Vector3(place(middle)));
            let ok = check
                .spread(&drag.before, &mut self.world, point)
                .is_none_or(|reshaping| reshaping.blocked.is_none());
            if ok {
                fits = middle;
            } else {
                blocked = middle;
            }
        }
        let length =
            ((to.x - from.x).powi(2) + (to.y - from.y).powi(2) + (to.z - from.z).powi(2)).sqrt();
        let fit = (fits * length >= 0.5).then(|| place(fits))?;
        let _ = self
            .world
            .set_property(point, "Position", Value::Vector3(fit));
        check.spread(&drag.before, &mut self.world, point);
        Some(fit)
    }

    /// How high the road `path`'s `point` stands over the ground under it,
    /// as its `Automatic` height reads it (`paths::ground_under_points`),
    /// when its height isn't held on the ground.
    pub(super) fn point_over_ground(&self, path: InstanceId, point: InstanceId) -> Option<f32> {
        over_ground_in(&self.world, path, point)
    }

    /// While `path`'s ground is still coming from drags let go: how far
    /// `point` is over the ground, where those drags were pressed
    /// ([`Pressed`]), or as its own drag kept it. `None` when its ground
    /// is in (read the world as it is).
    fn pressed_over_ground(&self, path: InstanceId, point: InstanceId) -> Option<Option<f32>> {
        let job = self.ground_job.as_ref()?;
        let pressed = job.pressed.as_ref()?;
        if !job.was.paths.contains(&path) {
            return None;
        }
        Some(match pressed.kept.get(&point) {
            Some(&kept) => kept,
            None => over_ground_in(&pressed.world, path, point),
        })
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
        let raise = (((f64::from(y) - ground) / step).round() * step).clamp(-most, most);
        let to_y = ground + raise;
        if let Some(drag) = self.road_drag.as_mut() {
            drag.lifted = Some(raise as f32);
        }
        let to = Vector3::new(at.x, ((to_y * 1000.0).round() / 1000.0) as f32 + 0.0, at.z);
        let _ = self
            .world
            .set_property(point, "Position", Value::Vector3(to));
        self.road_reshaping_spread(point);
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
        // Within a unit, it's on the ground (as an Automatic road takes
        // it): a point dragged over its road's own levelled strip read
        // "-0.38 under the ground" (2026-12-30).
        let over = self
            .point_over_ground(path, point)
            .filter(|over| over.abs() > axcenity_procedural::elevation::ON_GROUND_WITHIN)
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
        self.road_reshaping_spread(point);
        true
    }

    /// The held drag of `point` was let go: its road's old ground goes back
    /// and the road lays its new ground, all one step with the move.
    /// Returns whether the move was kept.
    pub(super) fn end_road_drag(&mut self, point: InstanceId) -> bool {
        let Some(drag) = self.road_drag.take() else {
            return true;
        };
        if drag.point != point {
            return true;
        }
        // A shape that can't be built: the point stops at the farthest
        // place on its way where the road still fits, or goes back (no
        // step) when there's none, and the status line says why.
        if let Some(why) = self
            .viewport
            .road_reshaping
            .take()
            .and_then(|reshaping| reshaping.blocked)
        {
            match self.farthest_fit(&drag, point) {
                Some(_) => {
                    self.toasts.warning(axcenity_locale::tr_args(
                        "The point stopped where the road still fits. {why}",
                        &[("why", &why.text())],
                    ));
                }
                None => {
                    self.world = drag.before;
                    self.toasts.warning(axcenity_locale::tr_args(
                        "The point went back. {why}",
                        &[("why", &why.text())],
                    ));
                    return false;
                }
            }
        }
        let name = self
            .world
            .get(point)
            .map(|p| p.name().to_owned())
            .unwrap_or_default();
        // Putting the ground back takes a while in a town (2.6 s): it's
        // done on a thread of its own, and lands in the world after this
        // step is recorded, which is still the step's world (it keeps the
        // world from before; the world after is whatever's live). Ground
        // still being put back from a drag before is stopped and joined to
        // this one's, so quick drags put it back once, at the end; this
        // step's world from before is then without that ground, and says so
        // for undo (`Owed`).
        if self.roads_in_background() && !drag.laid.is_empty() {
            let mut pressed = self
                .ground_job
                .as_mut()
                .and_then(|job| job.pressed.take())
                .unwrap_or_else(|| Pressed {
                    world: drag.before.clone(),
                    kept: HashMap::new(),
                });
            let over = match drag.lifted {
                Some(lifted) => (lifted.abs() > axcenity_procedural::elevation::ON_GROUND_WITHIN)
                    .then_some(lifted),
                None => drag.raise,
            };
            pressed.kept.insert(point, over);
            self.history
                .record_world(&mut self.world, format!("Move {name}"), drag.before);
            let step = self.history.last_number();
            let mut was = drag.laid.clone();
            if let Some(earlier) = self.cancel_ground() {
                was = earlier.and(&drag.laid);
                self.ground_owed.before.insert(step, earlier);
            }
            self.start_ground(was);
            if let Some(job) = self.ground_job.as_mut() {
                job.pressed = Some(pressed);
            }
            return true;
        }
        self.put_ground_back(&drag.laid);
        self.history
            .record_world(&mut self.world, format!("Move {name}"), drag.before);
        true
    }

    /// Each frame, first: the ground being put back on its own thread goes
    /// in as it's ready (the moved roads' own first, then the rest). The
    /// frame never waits for it: a click, a key or another drag goes on
    /// meanwhile.
    pub(super) fn ground_frame(&mut self, _ctx: &egui::Context) {
        while self.ground_job.is_some() && self.finish_ground(false) {}
    }

    /// Starts putting back the ground `was` laid on a thread of its own, or
    /// here and now when no thread can be started.
    fn start_ground(&mut self, was: LaidGround) {
        self.ground_job = GroundJob::start(&self.world, was.clone());
        if self.ground_job.is_none() {
            self.put_ground_back(&was);
        }
    }

    /// A new world (another project, or none): the ground still being put
    /// back, and what undo and redo owe, were the old one's.
    pub(super) fn forget_ground_work(&mut self) {
        self.cancel_ground();
        self.ground_owed = Owed::default();
    }

    /// Stops the ground being put back, if any, and returns what it was
    /// putting back. The world keeps what had landed of it.
    pub(super) fn cancel_ground(&mut self) -> Option<LaidGround> {
        let job = self.ground_job.take()?;
        job.cancel.store(true, Ordering::Relaxed);
        Some(job.was)
    }

    /// After an undo (`undo`) or redo of World step `number`, with the
    /// ground `pending` that was being put back stopped for it: what the
    /// world it went to still needs is put back, on its own thread.
    pub(super) fn ground_after_step(
        &mut self,
        undo: bool,
        number: u64,
        pending: Option<LaidGround>,
    ) {
        let owed = if undo {
            // The world after it (now kept for redo) hadn't its ground yet.
            if let Some(pending) = pending {
                self.ground_owed.after.insert(number, pending);
            }
            self.ground_owed.before.get(&number).cloned()
        } else {
            self.ground_owed.after.remove(&number)
        };
        if let Some(owed) = owed {
            self.start_ground(owed);
        }
    }

    /// Puts what's ready of the ground being put back in the world (or,
    /// with `wait`, all of it once it is), and returns whether something
    /// landed. Should a terrain have changed meanwhile, it's put back
    /// again, on the terrain as it is now; should its thread have stopped,
    /// Output says so and the ground stays as it is.
    pub(super) fn finish_ground(&mut self, wait: bool) -> bool {
        let Some(job) = &self.ground_job else {
            return false;
        };
        let stopped = || Err("its thread stopped".to_owned());
        let made: GroundMade = if wait {
            // The last stage: earlier ones are only on the way to it.
            loop {
                match job.made.recv() {
                    Ok(Ok(stage)) if !stage.last => continue,
                    Ok(made) => break made,
                    Err(_) => break stopped(),
                }
            }
        } else {
            match job.made.try_recv() {
                Ok(made) => made,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => stopped(),
            }
        };
        let as_it_was = job.from.iter().all(|(terrain, data)| {
            self.world
                .terrain(*terrain)
                .is_some_and(|now| Arc::ptr_eq(now, data))
        });
        match made {
            Ok(stage) if as_it_was => {
                let mut landed = Vec::new();
                for (terrain, data) in stage.terrains {
                    let Some((_, was)) = job.from.iter().find(|(from, _)| *from == terrain) else {
                        continue;
                    };
                    if !Arc::ptr_eq(was, &data) {
                        landed.push((Arc::clone(was), Arc::clone(&data)));
                        self.world.set_terrain(terrain, data);
                    }
                }
                self.ground_landed(&landed);
                for warning in stage.warnings {
                    self.output.warning(warning);
                }
                let last = stage.last;
                if let Some(job) = self.ground_job.as_mut() {
                    // The next stage goes on from what landed.
                    for (_, data) in &mut job.from {
                        if let Some((_, now)) =
                            landed.iter().find(|(was, _)| Arc::ptr_eq(was, data))
                        {
                            *data = Arc::clone(now);
                        }
                    }
                }
                if last {
                    self.ground_job = None;
                }
            }
            Ok(_) => {
                // A terrain changed meanwhile (sculpted, or another job's):
                // put it back again from the terrain as it is now.
                let job = self.ground_job.take().expect("checked above");
                job.cancel.store(true, Ordering::Relaxed);
                if wait {
                    self.put_ground_back(&job.was);
                } else {
                    self.start_ground(job.was);
                }
            }
            Err(why) => {
                self.ground_job = None;
                self.output.warning(format!(
                    "The ground the moved road left couldn't be put back, so it stays as it \
                     was: {why}."
                ));
            }
        }
        true
    }

    /// Ground that landed (each terrain's from and to) goes into the world
    /// kept by a drag under way too, so it isn't lost when that drag goes
    /// back, and is that drag's world from before.
    fn ground_landed(&mut self, landed: &[(Arc<TerrainData>, Arc<TerrainData>)]) {
        if landed.is_empty() {
            return;
        }
        let swap = |world: &mut World| {
            for (terrain, _) in super::terrain_paths::terrains_in(world) {
                let Some(now) = world.terrain(terrain).cloned() else {
                    continue;
                };
                if let Some((_, to)) = landed.iter().find(|(from, _)| Arc::ptr_eq(from, &now)) {
                    world.set_terrain(terrain, Arc::clone(to));
                }
            }
        };
        if let Some(drag) = self.road_drag.as_mut() {
            swap(&mut drag.before);
        }
        if let Some(before) = self.point_nudge_before() {
            swap(before);
        }
    }

    /// The roads whose ground is being put back, shown as being made.
    pub(super) fn roads_with_ground_coming(&self) -> Vec<InstanceId> {
        self.ground_job
            .as_ref()
            .map(|job| job.was.paths.clone())
            .unwrap_or_default()
    }
}

/// How far `point` of road `path` is over the ground beside it in `world`
/// (`paths::ground_under_points`), `None` for a point held on the ground.
fn over_ground_in(world: &World, path: InstanceId, point: InstanceId) -> Option<f32> {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::paths;
    if Elevation::of(world, point) == Elevation::Ground {
        return None;
    }
    let settings = world.get(path).and_then(PathSettings::of)?;
    let spline = paths::spline_of(world, path)?;
    let y = world.get(point)?.property("Position")?.as_vector3()?.y;
    let ground = paths::ground_under_points(world, &settings, spline)
        .into_iter()
        .find(|(id, _)| *id == point)?
        .1?;
    Some(y - ground)
}

/// Held by a test to keep every ground job under way till it lets go.
#[cfg(test)]
pub(super) static GROUND_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What a ground job sends back, a stage at a time: each terrain as it is
/// so far, the warnings of laying the roads again, and whether it's done;
/// or why it couldn't.
type GroundMade = Result<GroundStage, String>;

/// A stage of a ground job: the moved roads' own ground first, then the
/// roads near them laid again (`last`).
struct GroundStage {
    terrains: Vec<(InstanceId, Arc<TerrainData>)>,
    warnings: Vec<String>,
    last: bool,
}

/// The ground a let go road point's road left being put back
/// ([`put_ground_back_in`]) in a copy of the world on a thread of its own.
pub(super) struct GroundJob {
    /// The ground its roads laid before, to put back in the frame instead
    /// should a terrain change meanwhile.
    was: LaidGround,
    /// Each terrain as the copy was made (or as the last stage landed).
    from: Vec<(InstanceId, Arc<TerrainData>)>,
    made: Receiver<GroundMade>,
    /// Set to stop it: it stops before laying the next road again.
    cancel: Arc<AtomicBool>,
    /// What the drags whose ground this puts back were pressed on, when
    /// drags started it.
    pressed: Option<Pressed>,
}

/// The world before the first of the drags whose ground is still coming
/// (its roads' lines and the ground under them still agree), and how far
/// over the ground each point dragged since was kept. Until the ground is
/// in, the ground beside a road is still the old line's, so a point's
/// height over it is read here: read in the world as it is, an unmoved
/// point next to a moved one read a unit or so off and was taken for a
/// raised one, and its next drag left it under the ground (2026-12-30).
pub(super) struct Pressed {
    world: World,
    kept: HashMap<InstanceId, Option<f32>>,
}

impl GroundJob {
    /// Starts putting back the ground `was` laid, in a copy of `world`.
    /// `None` when no thread could be started.
    fn start(world: &World, was: LaidGround) -> Option<Self> {
        let each_terrain = |world: &World| -> Vec<(InstanceId, Arc<TerrainData>)> {
            super::terrain_paths::terrains_in(world)
                .into_iter()
                .filter_map(|(terrain, _)| Some((terrain, Arc::clone(world.terrain(terrain)?))))
                .collect()
        };
        let from = each_terrain(world);
        let mut copy = world.clone();
        let laid = was.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancel);
        let (send, made) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("road ground".into())
            // Laying a road's ground recurses deep, as making its pieces does.
            .stack_size(32 << 20)
            .spawn(move || {
                // Tests hold this to keep a job under way.
                #[cfg(test)]
                drop(GROUND_GATE.lock());
                let first = send.clone();
                let back = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    // The moved roads' own ground goes in first (most of
                    // what's seen), then the roads near them laid again.
                    let mut moved = |world: &World, warnings: Vec<String>| {
                        let _ = first.send(Ok(GroundStage {
                            terrains: each_terrain(world),
                            warnings,
                            last: false,
                        }));
                    };
                    let stopped = || stop.load(Ordering::Relaxed);
                    let (_, warnings) = put_ground_back_in(&mut copy, &laid, &mut moved, &stopped);
                    GroundStage {
                        terrains: each_terrain(&copy),
                        warnings,
                        last: true,
                    }
                }))
                .map_err(|_| "its thread stopped".to_owned());
                if !stop.load(Ordering::Relaxed) {
                    let _ = send.send(back);
                }
            })
            .ok()?;
        Some(Self {
            was,
            from,
            made,
            cancel,
            pressed: None,
        })
    }
}

/// How far past its reach a road reads the ground beside it, for its
/// height (`paths` `GROUND_READ`), and a little more.
const READ_MARGIN: f32 = 4.0;

/// How far a road's line may lie from its Spline's curve, seen from
/// above (its lane offset, and the curve's points this far apart), and a
/// little more.
const CURVE_MARGIN: f32 = 10.0;

/// Whether the road `road`'s Spline's curve comes within reach of the
/// ground `was` laid: a cheap look, from above, before its line is worked
/// out. A road whose curve can't be had is taken to.
fn comes_near(world: &World, road: InstanceId, was: &LaidGround) -> bool {
    let Some(settings) = world.get(road).and_then(PathSettings::of) else {
        return false;
    };
    let Some(curve) = world
        .get(road)
        .and_then(|r| r.parent())
        .and_then(|spline| axcenity_core::spline::SplineCurve::of(world, spline))
    else {
        return true;
    };
    let line = curve.polyline(2.0);
    was.roads.iter().any(|(_, old, _, old_reach)| {
        let within = ground_back::reach(&settings) + old_reach + READ_MARGIN + CURVE_MARGIN;
        line.iter().any(|p| {
            old.iter()
                .any(|q| Vec2::new(p.x - q.x, p.z - q.z).length() <= within)
        })
    })
}

/// Where a terrain's ground changed (height, paint, grass, mowing or
/// holes), as places seen from above, bucketed for finding those near a
/// road's line.
struct ChangedGround {
    cells: HashMap<(i32, i32), Vec<Vec2>>,
}

/// The size of a bucket of [`ChangedGround`].
const CHANGED_CELL: f32 = 8.0;

impl ChangedGround {
    fn between(before: &TerrainData, after: &TerrainData, placement: &Placement) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<Vec2>> = HashMap::new();
        let (width, _) = after.size();
        for i in 0..after.heights().len() {
            let changed = before.heights().get(i) != after.heights().get(i)
                || differs(before.paint(), after.paint(), i)
                || differs(before.grass(), after.grass(), i)
                || differs(before.mown(), after.mown(), i)
                || differs(before.holes(), after.holes(), i)
                || before.paint().len() != after.paint().len()
                || before.holes().len() != after.holes().len();
            if changed {
                let grid = Vec2::new((i % width) as f32, (i / width) as f32);
                let at = placement.to_world_xz(after, grid);
                cells.entry(Self::cell(at)).or_default().push(at);
            }
        }
        Self { cells }
    }

    fn cell(at: Vec2) -> (i32, i32) {
        // (`at` is a place seen from above: its Y is the world's Z.)
        (
            (at.x / CHANGED_CELL).floor() as i32,
            (at.y / CHANGED_CELL).floor() as i32,
        )
    }

    /// Whether any of it lies within `reach` of `line`.
    fn near(&self, line: &[Vec3], reach: f32) -> bool {
        if self.cells.is_empty() {
            return false;
        }
        let around = (reach / CHANGED_CELL).ceil() as i32;
        line.iter().any(|p| {
            let at = Vec2::new(p.x, p.z);
            let (cx, cz) = Self::cell(at);
            (cx - around..=cx + around).any(|x| {
                (cz - around..=cz + around).any(|z| {
                    self.cells
                        .get(&(x, z))
                        .is_some_and(|points| points.iter().any(|q| q.distance(at) <= reach))
                })
            })
        })
    }
}

/// Whether sample `i` of one terrain layer differs from another's (a
/// layer only one of them has counts as the same: the lengths are
/// compared on their own).
fn differs<T: PartialEq>(a: &[T], b: &[T], i: usize) -> bool {
    a.len() == b.len() && a.get(i) != b.get(i)
}

/// The ground `paths` lay now, on every terrain of `world`.
pub(super) fn laid_ground_in(world: &World, paths: &[InstanceId]) -> LaidGround {
    let mut laid = LaidGround {
        paths: paths.to_vec(),
        ..LaidGround::default()
    };
    for (terrain, placement) in super::terrain_paths::terrains_in(world) {
        let Some(data) = world.terrain(terrain) else {
            continue;
        };
        let cell = placement.cell_size(data).min_element().max(1e-3);
        for &path in paths {
            let Some(settings) = world.get(path).and_then(PathSettings::of) else {
                continue;
            };
            if let Some((line, held)) =
                axcenity_procedural::road_line_held(world, path, (cell / 2.0).max(0.25))
            {
                let under = ground_back::ground_before(data, &placement, &line);
                let reach = axcenity_procedural::paths::laid_reach(&line, &held, &under, &settings)
                    .max(ground_back::reach(&settings));
                laid.roads.push((terrain, line, settings, reach));
            }
        }
    }
    laid
}

/// Puts back the ground `was` laid where no road lays it now, then lays
/// again every road that comes near it, in `world`, with the warnings of
/// laying them. No undo step of its own. True when some of it had nothing
/// kept from before its road (one laid before the ground was kept) and
/// was smoothed between its banks.
fn put_ground_back_in(
    world: &mut World,
    was: &LaidGround,
    moved: &mut dyn FnMut(&World, Vec<String>),
    stopped: &dyn Fn() -> bool,
) -> (bool, Vec<String>) {
    put_ground_back_near(world, was, moved, stopped, true)
}

/// [`put_ground_back_in`]; with `near_only`, the other roads lay their
/// ground again only near where it changed ([`relay_places`]), else all
/// along them (as tests compare).
pub(super) fn put_ground_back_near(
    world: &mut World,
    was: &LaidGround,
    moved: &mut dyn FnMut(&World, Vec<String>),
    stopped: &dyn Fn() -> bool,
    near_only: bool,
) -> (bool, Vec<String>) {
    if was.is_empty() {
        return (false, Vec::new());
    }
    // Each terrain before anything here changes it, to tell where it did.
    let first: Vec<(InstanceId, Arc<TerrainData>)> = super::terrain_paths::terrains_in(world)
        .into_iter()
        .filter_map(|(terrain, _)| Some((terrain, Arc::clone(world.terrain(terrain)?))))
        .collect();
    let roads: Vec<InstanceId> = world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::TerrainPath)
        })
        .collect();
    // Each road's line, worked out once for both below: only for the
    // roads changed and those whose curve comes near the ground that goes
    // back (working a road's line out reads the ground all along it,
    // about a fifth of a second for a long road).
    let each: Vec<(InstanceId, LaidGround)> = roads
        .iter()
        .filter(|&&road| was.paths.contains(&road) || comes_near(world, road, was))
        .map(|&road| (road, laid_ground_in(world, &[road])))
        .collect();
    // Each line in blocks, so ground far from it is told at once.
    let now_blocks: Vec<_> = each
        .iter()
        .flat_map(|(_, laid)| laid.roads.iter())
        .map(|(on, line, path, _)| (*on, line, path, LineBlocks::new(line)))
        .collect();
    // Where the ground changed, on each terrain, and whether plants
    // were put back.
    let mut changed_at: Vec<(InstanceId, ChangedGround)> = Vec::new();
    let mut regrown = false;
    let mut unkept = false;
    for (terrain, placement) in super::terrain_paths::terrains_in(world) {
        let Some(data) = world.terrain(terrain) else {
            continue;
        };
        let mut data = TerrainData::clone(data);
        let layers = axcenity_terrain::materials::layers(world, terrain);
        let index_of = |wanted: &str| {
            (!wanted.is_empty())
                .then(|| {
                    layers
                        .iter()
                        .position(|&layer| world.get(layer).is_some_and(|l| l.name() == wanted))
                })
                .flatten()
        };
        let kept = |at: Vec2| {
            now_blocks
                .iter()
                .filter(|(on, ..)| *on == terrain)
                .any(|(_, line, path, blocks)| {
                    ground_back::lays_ground_at_in(line, blocks, path, at)
                })
        };
        let mut changed = 0;
        for (on, line, path, reach) in &was.roads {
            if *on != terrain {
                continue;
            }
            // The ground as it was before the road, where it was kept;
            // else (a road laid before it was) smoothed between its
            // banks.
            let back = ground_back::lay_back_within(&mut data, &placement, line, &kept, *reach);
            changed += back.restored + back.foliage;
            regrown |= back.foliage > 0;
            if !back.handled.is_empty() || back.foliage > 0 {
                continue;
            }
            unkept = true;
            let paint = [index_of(&path.layer), index_of(&path.shoulder_layer)];
            changed += ground_back::smooth_back(&mut data, &placement, line, path, paint, &kept);
        }
        if changed > 0 {
            if let Some(before) = world.terrain(terrain) {
                changed_at.push((terrain, ChangedGround::between(before, &data, &placement)));
            }
            world.set_terrain(terrain, Arc::new(data));
        }
    }
    // The roads changed, and those that lay ground where it changed
    // (or read it beside themselves), lay their own ground again: only
    // those, as laying a road takes a while (each road crossing a
    // dragged one was laid again, a second of every let go in a town).
    let lays_where_changed = |terrain: InstanceId, line: &[Vec3], reach: f32| {
        changed_at
            .iter()
            .any(|(on, changed)| *on == terrain && changed.near(line, reach + READ_MARGIN))
    };
    // Plants put back aren't compared: with any, every road near the
    // old one lays its ground again, as each did before.
    let near = |line: &[Vec3], reach: f32| {
        was.roads.iter().any(|(_, old, _, old_reach)| {
            let reach = reach + old_reach;
            line.iter().any(|p| {
                old.iter()
                    .any(|q| Vec2::new(p.x - q.x, p.z - q.z).length() <= reach)
            })
        })
    };
    let mut again: Vec<InstanceId> = each
        .iter()
        .filter(|(road, laid)| {
            was.paths.contains(road)
                || laid.roads.iter().any(|(terrain, line, _, reach)| {
                    if regrown {
                        near(line, *reach)
                    } else {
                        lays_where_changed(*terrain, line, *reach)
                    }
                })
        })
        .map(|&(road, _)| road)
        .collect();
    // The moved roads first, then the others near them.
    again.sort_by_key(|road| !was.paths.contains(road));
    let mut warnings = Vec::new();
    // Where the ground changed, the old lines' put back and the moved
    // roads laid again, once they are.
    let mut since_first: Option<Vec<(InstanceId, ChangedGround)>> = None;
    for road in again {
        if stopped() {
            break;
        }
        let moved_road = was.paths.contains(&road);
        if since_first.is_none() && !moved_road {
            moved(world, std::mem::take(&mut warnings));
            since_first = Some(changed_since(world, &first));
        }
        let Some(settings) = world.get(road).and_then(PathSettings::of) else {
            continue;
        };
        let name = world
            .get(road)
            .and_then(|r| r.parent())
            .and_then(|s| world.get(s))
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        let laid = each
            .iter()
            .find(|(each, _)| *each == road)
            .map(|(_, laid)| laid);
        let places = |terrain: InstanceId, line: &[Vec3]| {
            relay_places(terrain, line, laid?, since_first.as_deref()?)
        };
        let near = (near_only && !moved_road).then_some(&places as super::terrain_paths::Near);
        warnings
            .extend(super::terrain_paths::apply_path_near(world, road, &settings, &name, near).1);
    }
    (unkept, warnings)
}

/// Where each terrain of `world` differs from how it was (`first`).
fn changed_since(
    world: &World,
    first: &[(InstanceId, Arc<TerrainData>)],
) -> Vec<(InstanceId, ChangedGround)> {
    super::terrain_paths::terrains_in(world)
        .into_iter()
        .filter_map(|(terrain, placement)| {
            let (_, before) = first.iter().find(|(on, _)| *on == terrain)?;
            let now = world.terrain(terrain)?;
            (!Arc::ptr_eq(before, now))
                .then(|| (terrain, ChangedGround::between(before, now, &placement)))
        })
        .collect()
}

/// How far past a road's reach its ground is laid again round where the
/// ground changed: what it reads beside itself for its height and how its
/// line's heights are smoothed along it (`paths` `GROUND_SMOOTHING`) are a
/// little farther than its reach.
const RELAY_MARGIN: f32 = READ_MARGIN + CHANGED_CELL;

/// Where a road that wasn't changed lays its ground again on `terrain`,
/// its line there now `line`: the ground that changed within its reach
/// (`changed`, and a bucket round it, for what the roads that changed lay
/// beside it), and round each point of its line that moved since `laid`
/// (its line before, which reads the ground beside it), out to its reach
/// and a margin. A sample's ground is laid from the line and itself
/// alone, so each there comes out as laying it all along would leave it;
/// the rest stays as it is, which laying it all along changed by up to a
/// unit at its other junctions (whichever road was laid last there had
/// its way) and its ends on a slope. `None` (all along it) when its line
/// can't be compared.
fn relay_places(
    terrain: InstanceId,
    line: &[Vec3],
    laid: &LaidGround,
    changed: &[(InstanceId, ChangedGround)],
) -> Option<Places> {
    let (_, before, _, reach) = laid.roads.iter().find(|(on, ..)| *on == terrain)?;
    if before.len() != line.len() {
        return None;
    }
    let reach = reach + RELAY_MARGIN;
    let mut places = Places::new();
    if let Some((_, changed)) = changed.iter().find(|(on, _)| *on == terrain) {
        let blocks = LineBlocks::new(line);
        for &cell in changed.cells.keys() {
            // (A bucket's corners are within one bucket of its middle.)
            let middle = (Vec2::new(cell.0 as f32, cell.1 as f32) + 0.5) * CHANGED_CELL;
            let near = axcenity_procedural::plan_index::nearest_on(line, &blocks, middle)
                .is_some_and(|(away, ..)| away <= reach + CHANGED_CELL);
            if near {
                places.add_around(cell, CHANGED_CELL);
            }
        }
    }
    for (now, was) in line.iter().zip(before) {
        if now != was {
            places.add_around(ChangedGround::cell(Vec2::new(now.x, now.z)), reach);
            places.add_around(ChangedGround::cell(Vec2::new(was.x, was.z)), reach);
        }
    }
    Some(places)
}

/// Where to lay a road's ground again ([`relay_places`]): buckets of
/// [`CHANGED_CELL`] units, and the box round them.
pub(super) struct Places {
    cells: std::collections::HashSet<(i32, i32)>,
    pub(super) min: Vec2,
    pub(super) max: Vec2,
}

impl Places {
    fn new() -> Self {
        Self {
            cells: Default::default(),
            min: Vec2::INFINITY,
            max: Vec2::NEG_INFINITY,
        }
    }

    pub(super) fn has(&self, at: Vec2) -> bool {
        self.cells.contains(&ChangedGround::cell(at))
    }

    /// The buckets within `reach` of bucket `cell` (and it).
    fn add_around(&mut self, cell: (i32, i32), reach: f32) {
        let cells = (reach / CHANGED_CELL).ceil() as i32;
        for x in cell.0 - cells..=cell.0 + cells {
            for z in cell.1 - cells..=cell.1 + cells {
                self.cells.insert((x, z));
            }
        }
        let corner = |x: i32, z: i32| Vec2::new(x as f32, z as f32) * CHANGED_CELL;
        self.min = self.min.min(corner(cell.0 - cells, cell.1 - cells));
        self.max = self.max.max(corner(cell.0 + cells + 1, cell.1 + cells + 1));
    }
}
