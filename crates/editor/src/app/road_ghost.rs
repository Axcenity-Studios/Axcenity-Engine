//! The road the Draw Road tool would lay, as a ghost (shared tool rule 9,
//! Paul 2026-12-29: "Elevated roads … do not have the blue ghost"). While
//! a road is drawn, the whole of it, the points placed and the leg to the
//! mouse, is made in a throwaway world (`viewport::ghost::Scratch`) with
//! the settings a click would give it, and drawn see-through at its real
//! height: its deck, piers, walls and tunnel mouths as the generator lays
//! them, blue, or red where the next leg can't go (the reason stays on the
//! tool's card). The part already laid (Lay as you go) is hidden under it
//! while the ghost shows, so the road reads as one.
//!
//! The ghost is made on a thread of its own, so drawing never waits for
//! it: the one before stays until the next is ready.
//!
//! While one of a road's points is dragged, its outline follows the mouse
//! and the road is laid again once it's let go (`spline_content.rs`), so
//! its pieces are drawn as the ghost where they are: blue, or red with the
//! reason on the drag's card.
//!
//! The throwaway world holds copies of what the road reads: the terrains,
//! the other roads (for junctions, clearance and piers kept off them) and
//! the blocks near it (a road over a block lies on its top).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use axcenity_procedural::PathPreset;
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::viewport::ghost::{Ghost, Scratch, Verdict};

/// Units past the road's ends and sides a block is copied from.
const PARTS_REACH: f32 = 30.0;
/// How soon to look again for a ghost being made away from the frame.
const LOOK_AGAIN: Duration = Duration::from_millis(30);
/// The stack of the thread a ghost is made on: laying a road goes deep.
const GHOST_STACK: usize = 32 << 20;

/// What a road ghost's thread gives back: the ghost and the world it was
/// made in, or nothing.
type Made = Option<(Ghost, Option<Scratch>)>;

/// The road's ghost being made on a thread of its own, so no frame waits
/// for it (in a town a road's ghost takes about a third of a second): the
/// one before is shown until it's ready.
#[derive(Default)]
pub(super) struct RoadGhostJob {
    making: Option<(u64, Receiver<Made>)>,
    /// In the tests, which look at the ghost straight after asking for it,
    /// it's made in the frame, unless this is set.
    pub(super) threaded_in_tests: bool,
}

impl EditorApp {
    /// Works out the ghost of the road being drawn or reshaped, for the
    /// viewport to draw: made again only when what a click would lay, or
    /// the world, changed, on a thread of its own (the last is kept
    /// meanwhile). How soon to look again, while one is being made.
    pub(in crate::app) fn update_road_ghost(&mut self) -> Option<Duration> {
        if self.playing() {
            self.clear_road_ghost();
            return None;
        }
        if let Some(reshaping) = self.road_drag_ghost() {
            let (key, ghost) = reshaping;
            self.road_ghost_job.making = None;
            self.viewport.road_ghost.update(key, || Some((ghost, None)));
            return None;
        }
        let Some(preset) = self.road_tool else {
            self.clear_road_ghost();
            return None;
        };
        let line = self.viewport.road_tool.would_lay(&self.world);
        if line.len() < 2 {
            self.clear_road_ghost();
            return None;
        }
        // One being made: shown once it's ready, then the next begun.
        if let Some((key, making)) = &self.road_ghost_job.making {
            match making.try_recv() {
                Err(TryRecvError::Empty) => return Some(LOOK_AGAIN),
                made => {
                    let (key, made) = (*key, made.ok().flatten());
                    self.road_ghost_job.making = None;
                    self.viewport.road_ghost.update(key, || made);
                }
            }
        }
        let blocked = self.viewport.road_tool.blocked;
        let shapes = &self.viewport.road_tool.shapes;
        let laying = self.ghost_carries_on(preset, &line);
        let mut hasher = DefaultHasher::new();
        // To a centimetre: a mouse that hardly moved lays the same road.
        for point in &line {
            (point * 100.0)
                .round()
                .to_array()
                .map(f32::to_bits)
                .hash(&mut hasher);
        }
        format!(
            "{preset:?}{:?}{:?}{blocked:?}{shapes:?}{laying:?}",
            self.road_options, self.road_draw
        )
        .hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        if self.viewport.road_ghost.key() == Some(key) {
            return None;
        }
        // Too steep, but on the ground shaped to fit: it fits.
        let verdict = match blocked.filter(|_| shapes.is_none()) {
            Some(blocked) => Verdict::Blocked(blocked.text()),
            None => Verdict::Fits,
        };
        let Some((mut scratch, path, ghost)) =
            self.road_ghost_world(preset, &line, laying, verdict)
        else {
            self.viewport.road_ghost.update(key, || None);
            return None;
        };
        let assets = self.assets.clone();
        let camera = self.viewport.render_camera();
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        let make = move || -> Made {
            scratch.make(&assets, &[path]);
            // The built-in materials its pieces name go into the project
            // first, as a laid road's do, or drawing them asks for files
            // that aren't there yet (an error in the Console for each).
            if let Some(folder) = &folder
                && let Some(spline) = scratch.world.get(path).and_then(|p| p.parent())
            {
                super::project_materials::write_named(folder, &scratch.world, spline, &assets);
            }
            let pieces = scratch.draw_items(&assets, camera, &[path]);
            Some((Ghost { pieces, ..ghost }, Some(scratch)))
        };
        if cfg!(test) && !self.road_ghost_job.threaded_in_tests {
            self.viewport.road_ghost.update(key, make);
            return None;
        }
        let (send, receive) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("road ghost".into())
            .stack_size(GHOST_STACK)
            .spawn(move || {
                // Gone when the drawing stopped meanwhile.
                let _ = send.send(make());
            });
        if started.is_err() {
            self.viewport.road_ghost.update(key, || None);
            return None;
        }
        self.road_ghost_job.making = Some((key, receive));
        Some(LOOK_AGAIN)
    }

    /// No road ghost, and none being made.
    fn clear_road_ghost(&mut self) {
        self.road_ghost_job.making = None;
        self.viewport.road_ghost.clear();
    }

    /// The road whose point is being dragged, as its ghost, and its key.
    fn road_drag_ghost(&self) -> Option<(u64, Ghost)> {
        let drag = self.road_drag.as_ref()?;
        let reshaping = self.viewport.road_reshaping.as_ref()?;
        let spline = crate::splines::spline_of(&self.world, drag.point)?;
        let verdict = match reshaping.blocked {
            Some(blocked) => Verdict::Blocked(blocked.text()),
            None => Verdict::Fits,
        };
        let mut hasher = DefaultHasher::new();
        (spline, verdict.reason()).hash(&mut hasher);
        let ghost = Ghost {
            tints: vec![spline],
            verdict,
            ..Ghost::default()
        };
        Some((hasher.finish(), ghost))
    }

    /// The Spline of the road a drawing through `line` lays more of, as a
    /// click would: the one being laid as it's drawn, or one whose end it
    /// begins at, carried on (`roads.rs` `lay_more`); and how.
    fn ghost_carries_on(
        &self,
        preset: PathPreset,
        line: &[Vec3],
    ) -> Option<(InstanceId, super::roads::LayingRun)> {
        let first = *line.first()?;
        let laying = self
            .laying_road
            .zip(self.laying_run.clone())
            .filter(|(_, run)| {
                Vec2::new(run.from.x - first.x, run.from.z - first.z).length() <= 0.25
            });
        let (path, run) = laying.or_else(|| self.carried_on(preset, first, None))?;
        let spline = self.world.get(path)?.parent()?;
        (self.world.get(spline)?.class() == ClassName::Spline).then_some((spline, run))
    }

    /// The world to make the ghost of a `preset` road through `line` in
    /// (carrying on the road `laying`, when it's being laid as it's
    /// drawn), the road there to make, and its ghost but for its pieces.
    fn road_ghost_world(
        &self,
        preset: PathPreset,
        line: &[Vec3],
        carries: Option<(InstanceId, super::roads::LayingRun)>,
        verdict: Verdict,
    ) -> Option<(Scratch, InstanceId, Ghost)> {
        let laying = carries.as_ref().map(|(spline, _)| *spline);
        let mut scratch = Scratch::of(&self.world, &self.road_ghost_roots(line, laying));
        self.shape_leg_ghost(&mut scratch);
        // The road laid so far (or carried on), with its drawn points to
        // the mouse; or a new one, set up as a click would.
        let run = carries.map(|(_, run)| run).unwrap_or_default();
        let kept: Vec<InstanceId> = run
            .kept
            .iter()
            .filter_map(|&id| scratch.copy_of(id))
            .collect();
        let spline = match laying.and_then(|spline| scratch.copy_of(spline)) {
            Some(copy) => {
                for point in crate::splines::points(&scratch.world, copy) {
                    if !kept.contains(&point) {
                        let _ = scratch.world.destroy(point);
                    }
                }
                copy
            }
            None => {
                let spline = scratch.add_new(None, ClassName::Spline, preset.name(), Vec::new())?;
                scratch.add_new(
                    Some(spline),
                    ClassName::TerrainPath,
                    preset.name(),
                    self.new_road_properties(preset),
                )?;
                spline
            }
        };
        let skip = usize::from(!kept.is_empty());
        let made = self.road_points(preset, line, false, true);
        super::roads::put_drawn_points(
            &mut scratch.world,
            spline,
            made.into_iter().skip(skip).collect(),
            run.at_start,
        );
        let path = scratch
            .world
            .get(spline)?
            .children()
            .iter()
            .copied()
            .find(|&id| {
                scratch
                    .world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::TerrainPath)
            })?;
        let ghost = Ghost {
            hides: laying.into_iter().collect(),
            verdict,
            // The ground isn't cut down to it until it's laid.
            nearer: true,
            ..Ghost::default()
        };
        Some((scratch, path, ghost))
    }

    /// What a road through `line` reads, to copy into its ghost's world:
    /// every terrain, every other road, the road being laid and the blocks
    /// near the line.
    fn road_ghost_roots(&self, line: &[Vec3], laying: Option<InstanceId>) -> Vec<InstanceId> {
        let world = &self.world;
        let workspace = world.workspace();
        let mut roots: Vec<InstanceId> = self.terrains().into_iter().map(|(id, _)| id).collect();
        roots.extend(
            world
                .all_below(workspace, |class| class == ClassName::TerrainPath)
                .into_iter()
                .filter_map(|path| world.get(path)?.parent())
                .filter(|&spline| {
                    world
                        .get(spline)
                        .is_some_and(|s| s.class() == ClassName::Spline)
                })
                .filter(|&spline| Some(spline) != laying),
        );
        roots.extend(laying);
        let (mut least, mut most) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for &point in line {
            least = least.min(point);
            most = most.max(point);
        }
        let reach = Vec3::new(PARTS_REACH, f32::INFINITY, PARTS_REACH);
        let (least, most) = (least - reach, most + reach);
        roots.extend(
            world
                .all_below(workspace, |class| {
                    matches!(class, ClassName::Part | ClassName::SpawnLocation)
                })
                .into_iter()
                .filter(|&part| {
                    axcenity_scene::instance_box(world, part).is_some_and(|at| {
                        let at = at.w_axis.truncate();
                        at.cmpge(least).all() && at.cmple(most).all()
                    })
                })
                .filter(|&part| {
                    !world
                        .get(part)
                        .and_then(|p| p.parent())
                        .and_then(|parent| world.get(parent))
                        .is_some_and(|parent| axcenity_core::spline::is_generator(parent.class()))
                }),
        );
        roots
    }

    /// The TerrainPath properties a new `preset` road drawn now gets, as
    /// `lay_road` sets them (but its photographed materials, which a
    /// ghost doesn't show).
    pub(super) fn new_road_properties(&self, preset: PathPreset) -> Vec<(&'static str, Value)> {
        let mut properties = preset.properties();
        if self.road_options.kind == preset {
            properties.extend(self.road_options.properties());
        }
        if self.road_draw.lift(preset).is_some()
            || self.road_draw.elevation == axcenity_core::spline::Elevation::Automatic
        {
            properties.extend(self.road_draw.structure_properties());
        }
        properties
    }
}
