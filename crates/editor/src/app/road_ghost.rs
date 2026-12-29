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
//! While one of a road's points is dragged, the road itself is laid again
//! as it moves (`road_ground.rs`), so its pieces are drawn as the ghost
//! where they are: blue, or red with the reason on the drag's card.
//!
//! The throwaway world holds copies of what the road reads: the terrains,
//! the other roads (for junctions, clearance and piers kept off them) and
//! the blocks near it (a road over a block lies on its top).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use axcenity_procedural::PathPreset;
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::viewport::ghost::{Ghost, Scratch, Verdict};

/// Units past the road's ends and sides a block is copied from.
const PARTS_REACH: f32 = 30.0;
/// How many times as long as the last ghost took to make the editor waits
/// before making the next, so a long road's ghost following the mouse
/// leaves it most of each second to draw in.
const PACE: u32 = 2;

/// When the road's ghost was last made and how long it took.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RoadGhostPace {
    made: Option<Instant>,
    took: Duration,
}

impl EditorApp {
    /// Works out the ghost of the road being drawn or reshaped, for the
    /// viewport to draw: made again only when what a click would lay, or
    /// the world, changed, and not sooner than [`PACE`] times as long as
    /// the last took after it (the last is kept meanwhile). How long until
    /// it may be made again, when it's waiting for that.
    pub(in crate::app) fn update_road_ghost(&mut self) -> Option<Duration> {
        if self.playing() {
            self.viewport.road_ghost.clear();
            return None;
        }
        if let Some(reshaping) = self.road_drag_ghost() {
            let (key, ghost) = reshaping;
            self.viewport.road_ghost.update(key, || Some((ghost, None)));
            return None;
        }
        let Some(preset) = self.road_tool else {
            self.viewport.road_ghost.clear();
            return None;
        };
        let line = self.viewport.road_tool.would_lay(&self.world);
        if line.len() < 2 {
            self.viewport.road_ghost.clear();
            return None;
        }
        let blocked = self.viewport.road_tool.blocked;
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
            "{preset:?}{:?}{:?}{blocked:?}{laying:?}",
            self.road_options, self.road_draw
        )
        .hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        if self.viewport.road_ghost.key() == Some(key) {
            return None;
        }
        let pace = self.road_ghost_pace;
        if let Some(made) = pace.made
            && self.viewport.road_ghost.ghost().is_some()
        {
            let wait = (pace.took * PACE).saturating_sub(made.elapsed());
            if !wait.is_zero() {
                return Some(wait);
            }
        }
        let verdict = match blocked {
            Some(blocked) => Verdict::Blocked(blocked.text()),
            None => Verdict::Fits,
        };
        let started = Instant::now();
        let built = self.road_ghost(preset, &line, laying, verdict);
        self.viewport.road_ghost.update(key, || built);
        self.road_ghost_pace = RoadGhostPace {
            made: Some(Instant::now()),
            took: started.elapsed(),
        };
        None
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

    /// The ghost of a `preset` road through `line` (carrying on the road
    /// `laying`, when it's being laid as it's drawn), and the world it was
    /// made in.
    fn road_ghost(
        &self,
        preset: PathPreset,
        line: &[Vec3],
        carries: Option<(InstanceId, super::roads::LayingRun)>,
        verdict: Verdict,
    ) -> Option<(Ghost, Option<Scratch>)> {
        let laying = carries.as_ref().map(|(spline, _)| *spline);
        let mut scratch = Scratch::of(&self.world, &self.road_ghost_roots(line, laying));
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
        scratch.make(&self.assets, &[path]);
        // The built-in materials its pieces name go into the project
        // first, as a laid road's do, or drawing them asks for files that
        // aren't there yet (an error in the Console for each).
        if let Some(project) = self.project.as_ref() {
            super::project_materials::write_named(
                &project.folder,
                &scratch.world,
                spline,
                &self.assets,
            );
        }
        let pieces = scratch.draw_items(&self.assets, self.viewport.render_camera(), &[path]);
        let ghost = Ghost {
            pieces,
            hides: laying.into_iter().collect(),
            verdict,
            ..Ghost::default()
        };
        Some((ghost, Some(scratch)))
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
    fn new_road_properties(&self, preset: PathPreset) -> Vec<(&'static str, Value)> {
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
