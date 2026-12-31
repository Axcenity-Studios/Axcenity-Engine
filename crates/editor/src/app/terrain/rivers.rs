//! The River tool in the viewport (`terrain::river`): click along where a
//! river runs, then double-click (a second click on the last point) or
//! press Enter to dig it. Until then a blue outline shows its banks up to
//! the mouse and a dashed line where its banks meet the land, with its
//! length, width and fall by the cursor (the earth it moves is in the
//! panel); red when it can't be made. One undo step each; the tool stays
//! armed.

use axcenity_terrain::river::{self, BANK, River, RiverPlan};

use super::grading::{length_label, volume_label};
use super::water_looks;
use super::*;
use crate::terrain_studio::side_text;
use crate::terrain_studio::{Drowned, FillPreview, RiverTool, TerrainStudio};
use crate::viewport::TerrainGhost;

/// A click this near the last point (units, seen from above) finishes the
/// river instead of adding a point: the second click of a double-click.
const SAME_POINT: f32 = 1.5;

/// Fill the low ground puts one sample in this many under water when the
/// terrain's own level would cover none or all of it.
const LOW_GROUND_SHARE: usize = 5;

/// A level that floods more than this share of the ground is too high for
/// Fill the low ground to keep.
const MOST_GROUND: f32 = 0.35;
/// Water this shallow or less (units) over the ground is the shore's: its
/// foam and wet edge. Fill the low ground keeps no more than
/// [`THIN_SHARE`] of the terrain that shallow, so its water doesn't lie
/// in a wide, ragged film over a plain with only its bumps out of it
/// (2026-12-29: a white rim like snow round new water, dark blots in it).
const THIN_WATER: f32 = 0.5;
/// See [`THIN_WATER`].
const THIN_SHARE: f32 = 0.04;

/// What the River tool is showing, kept between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct RiverView {
    /// The ground under the mouse.
    pub hover: Option<Vec3>,
    /// What the preview was worked out from, and the preview.
    pub key: String,
    pub ghost: Option<TerrainGhost>,
}

impl RiverView {
    /// The preview to draw while `studio`'s River tool has points down.
    pub(in crate::app) fn shown(&self, studio: &TerrainStudio) -> Option<&TerrainGhost> {
        (studio.tool == Some(TerrainTool::River) && !studio.river.points.is_empty())
            .then_some(self.ghost.as_ref())
            .flatten()
    }
}

impl RiverTool {
    /// The river through the points so far and then `next` (the mouse),
    /// if there is one.
    pub(super) fn river_to(&self, next: Option<Vec3>) -> River {
        let line = self
            .points
            .iter()
            .chain(next.as_ref())
            .map(|p| Vec2::new(p.x, p.z))
            .collect();
        let mut made = River::new(line);
        made.width = self.width;
        made.depth = self.depth;
        made.sides.side_slope = self.bank_slope;
        made
    }
}

/// The terrain's flood level (world Y) when its Water is on.
pub(super) fn flood_of(world: &World, terrain: InstanceId) -> Option<f32> {
    let instance = world.get(terrain)?;
    (instance.property("Water").and_then(Value::as_bool) == Some(true)).then(|| {
        instance
            .property("WaterLevel")
            .and_then(Value::as_number)
            .map(|level| level as f32)
            .filter(|level| level.is_finite())
            .unwrap_or(0.0)
    })
}

/// The outline of a strip round `line` (world, each point at the height
/// to draw it), `left[i]` units to its left and `right[i]` to its right at
/// each point, as a closed line.
pub(super) fn strip_outline(line: &[Vec3], left: &[f32], right: &[f32]) -> Vec<Vec3> {
    if line.len() < 2 || left.len() != line.len() || right.len() != line.len() {
        return Vec::new();
    }
    let across = sideways(line);
    let lift = Vec3::Y * 0.08;
    let mut points: Vec<Vec3> = (0..line.len())
        .map(|i| line[i] + Vec3::new(across[i].x, 0.0, across[i].y) * left[i] + lift)
        .collect();
    points.extend(
        (0..line.len())
            .rev()
            .map(|i| line[i] - Vec3::new(across[i].x, 0.0, across[i].y) * right[i] + lift),
    );
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// Each point of `line`'s direction to its left seen from above, between
/// its two segments' (a mitre, kept from growing too long at sharp bends).
fn sideways(line: &[Vec3]) -> Vec<Vec2> {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    (0..line.len())
        .map(|i| {
            let before = flat(line[i]) - flat(line[i.saturating_sub(1)]);
            let after = flat(line[(i + 1).min(line.len() - 1)]) - flat(line[i]);
            let along =
                (before.normalize_or_zero() + after.normalize_or_zero()).normalize_or_zero();
            let side = along.perp();
            let one = after.perp().normalize_or_zero();
            let one = if one == Vec2::ZERO {
                before.perp().normalize_or_zero()
            } else {
                one
            };
            side / side.dot(one).abs().max(0.5)
        })
        .collect()
}

/// Every `step`th item of `line`, and its last.
pub(super) fn thinned<T: Copy>(line: &[T], step: usize) -> Vec<T> {
    let step = step.max(1);
    let mut out: Vec<T> = line.iter().step_by(step).copied().collect();
    if line.len() > 1 && !(line.len() - 1).is_multiple_of(step) {
        out.extend(line.last().copied());
    }
    out
}

/// How far from `line`'s middle, to its left and to its right at each of
/// its points, `planned` changes the ground: where its banks meet the land.
/// Never inside `halves`, and smoothed so it reads as one line.
fn reach_sides(
    planned: &RiverPlan,
    line: &[Vec3],
    halves: &[f32],
    data: &TerrainData,
    placement: &Placement,
) -> (Vec<f32>, Vec<f32>) {
    let flat: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    let across = sideways(line);
    let (mut left, mut right) = (halves.to_vec(), halves.to_vec());
    let (size_x, _) = data.size();
    for &(index, _) in &planned.ground.changes {
        let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
        let at = placement.to_world_xz(data, grid);
        // The nearest point of the line, and which side `at` is on.
        let Some((nearest, _)) = flat
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.distance_squared(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        // Past either end, the land the bank's rounding touches belongs to
        // no point's side.
        let last = flat.len() - 1;
        let forward = (flat[(nearest + 1).min(last)] - flat[nearest.saturating_sub(1)])
            .normalize_or_zero()
            .dot(at - flat[nearest]);
        if (nearest == 0 && forward < -1.0) || (nearest == last && forward > 1.0) {
            continue;
        }
        let offset = (at - flat[nearest]).dot(across[nearest].normalize_or_zero());
        let side = if offset >= 0.0 { &mut left } else { &mut right };
        side[nearest] = side[nearest].max(offset.abs());
    }
    for side in [&mut left, &mut right] {
        for _ in 0..2 {
            let was = side.clone();
            for i in 0..was.len() {
                let (a, b) = (was[i.saturating_sub(1)], was[(i + 1).min(was.len() - 1)]);
                side[i] = ((a + 2.0 * was[i] + b) / 4.0).max(halves[i]);
            }
        }
    }
    (left, right)
}

impl EditorApp {
    /// The mouse over the terrain while the River tool is held: hover
    /// updates the preview, a click adds a point, and a click on the last
    /// point digs the river.
    pub(super) fn river_pointer(&mut self, terrain: InstanceId, pointer: TerrainPointer) {
        self.river_view.hover = pointer.point;
        if pointer.pressed
            && let Some(point) = pointer.point
        {
            let again = self.terrain.river.points.last().is_some_and(|last| {
                Vec2::new(point.x - last.x, point.z - last.z).length() < SAME_POINT
            });
            if again {
                self.finish_river(terrain);
            } else {
                self.terrain.river.points.push(point);
            }
        }
        self.refresh_river_ghost(terrain);
    }

    /// Digs the river through the points clicked as one undo step, and
    /// waits for the next one's first point.
    pub(super) fn finish_river(&mut self, terrain: InstanceId) {
        let made = self.river_on(terrain, None);
        if self.terrain.river.points.len() < 2 {
            return;
        }
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let planned = river::plan(data, &placement, &made);
        self.terrain.river.points.clear();
        self.terrain.river.earth = None;
        self.river_view.key.clear();
        self.river_view.ghost = None;
        if let Some(why) = digs_nothing(&planned, &made, data, &placement) {
            self.output.warning(format!("{why}, so nothing was dug."));
            return;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.rect());
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        river::write(data, &planned);
        // Its waterline a little uneven, in the same step.
        self.roughen_waterline(
            terrain,
            axcenity_terrain::waterline::Waterline::River,
            &mut recorder,
        );
        let Some(edit) = self
            .world
            .terrain(terrain)
            .and_then(|data| recorder.finish(data))
        else {
            return;
        };
        let before = history::snapshot(&self.world, terrain);
        // A river on a terrain whose water look is still the default takes
        // a pond's, in the same undo step, as painted water does.
        if water_looks::preset_if_default(&mut self.world, terrain, water_looks::INLAND) {
            self.output.info(water_looks::INLAND_NOTE);
        }
        let planted = self.plant_banks(terrain);
        let planting = !planted.is_empty();
        let after = history::snapshot(&self.world, terrain);
        self.history.record_terrain_and_tree(
            &mut self.world,
            terrain,
            "Dig River".to_owned(),
            TerrainChange::Stroke(edit),
            before,
            after,
            planted,
        );
        if planting {
            self.generate_frame();
        }
        self.output.info(format!(
            "River: {} long, falls {}, {} dug, {} built up.",
            length_label(made.length()),
            length_label(planned.fall),
            volume_label(planned.ground.cut),
            volume_label(planned.ground.fill),
        ));
    }
    /// The level Fill the low ground floods `terrain` to (world Y), and the
    /// share of its ground under it: the level it has if that puts some
    /// ground under water but not most, else where a fifth of it is under
    /// (half a unit over a flat plain).
    pub(in crate::app) fn low_ground_level(&self, terrain: InstanceId) -> Option<(f32, f32)> {
        let instance = self.world.get(terrain)?;
        let placement = Placement::of(instance)?;
        let data = self.world.terrain(terrain)?;
        let level = instance
            .property("WaterLevel")
            .and_then(Value::as_number)
            .map(|level| level as f32)
            .filter(|level| level.is_finite());
        // The dry ground's, away from painted water: a dug pond's bed and
        // bank are the pond's own, and counted they made the plain's own
        // level look like one that floods a little (2026-12-31: on a new
        // terrain with a pond dug in it, Fill flooded the pond's bank and
        // nothing else).
        let by_paint = by_painted_water(data, PAINTED_REACH);
        let mut heights: Vec<f32> = data
            .heights()
            .iter()
            .zip(&by_paint)
            .filter(|&(_, &by)| !by)
            .map(|(&height, _)| placement.world_y(height))
            .collect();
        if heights.is_empty() {
            heights = data
                .heights()
                .iter()
                .map(|&height| placement.world_y(height))
                .collect();
        }
        heights.sort_by(f32::total_cmp);
        let (&lowest, &highest) = (heights.first()?, heights.last()?);
        // The level it has, if that floods some of the ground but not
        // most of it (as a level set before and turned off would).
        let floods = |level: f32| {
            heights.partition_point(|&height| height < level) as f32 / heights.len() as f32
        };
        let mut level = match level {
            Some(level) if level > lowest && floods(level) < MOST_GROUND => level,
            // Flat ground: a little over it.
            _ if highest - lowest < 0.01 => lowest + 0.5,
            // Mostly a flat plain (a new terrain with a hill raised on it):
            // the fifth lowest is the plain itself, which floods nothing,
            // so a little over the plain, the hill an island (2026-12-29
            // beginner's pass: the button seemed to do nothing).
            _ => match heights[heights.len() / LOW_GROUND_SHARE] {
                level if floods(level) <= 0.0 => lowest + 0.5,
                level => level,
            },
        };
        // A level in among a plain's bumps leaves a film of water over
        // it: up over the plain instead, so it's water, not a wet patch.
        let thin = |level: f32| floods(level) - floods(level - THIN_WATER);
        while thin(level) > THIN_SHARE && level < highest {
            level += 0.1;
        }
        Some((level, floods(level)))
    }

    /// Fill the low ground: `terrain`'s flood shown at
    /// [`low_ground_level`](Self::low_ground_level) as a preview, which
    /// Fill it keeps as one undo step and Cancel puts back.
    pub(in crate::app) fn fill_low_ground(&mut self, terrain: InstanceId) {
        self.cancel_fill_preview();
        let Some((level, share)) = self.low_ground_level(terrain) else {
            return;
        };
        let Some(instance) = self.world.get(terrain) else {
            return;
        };
        let before = (
            instance.property("Water").and_then(Value::as_bool) == Some(true),
            instance
                .property("WaterLevel")
                .and_then(Value::as_number)
                .unwrap_or(0.0),
        );
        let drowns = self.drowned_by(terrain, level);
        self.terrain.fill_preview = Some(FillPreview {
            terrain,
            level,
            share,
            before,
            drowns,
        });
        self.show_fill(terrain, true, f64::from(level));
    }

    /// What `terrain`'s flood at `level` (world Y) would put under water
    /// that was made: painted water lower than it, and pieces in the
    /// Workspace standing on ground under it.
    pub(in crate::app) fn drowned_by(&self, terrain: InstanceId, level: f32) -> Drowned {
        let (Some(placement), Some(data)) = (
            self.world.get(terrain).and_then(Placement::of),
            self.world.terrain(terrain),
        ) else {
            return Drowned::default();
        };
        let water = data
            .water()
            .iter()
            .filter(|&&w| w != axcenity_core::NO_WATER && placement.world_y(w) < level)
            .count();
        let workspace = self.world.workspace();
        let pieces = self
            .world
            .all_below(workspace, |class| {
                matches!(
                    class,
                    ClassName::Part | ClassName::MeshPart | ClassName::Model
                )
            })
            .into_iter()
            .filter(|&id| {
                // Only whole pieces: a model's own parts count once, as it.
                let parent = self.world.get(id).and_then(|i| i.parent());
                parent.is_none_or(|p| {
                    p == workspace
                        || self
                            .world
                            .get(p)
                            .is_some_and(|i| i.class() == ClassName::Folder)
                })
            })
            .filter_map(|id| piece_spot(&self.world, id))
            .filter(|at| {
                placement
                    .ground_y(data, at.x, at.z)
                    .is_some_and(|ground| ground < level)
            })
            .count();
        Drowned { water, pieces }
    }

    /// Sets `terrain`'s flood without an undo step (the preview's).
    fn show_fill(&mut self, terrain: InstanceId, water: bool, level: f64) {
        let _ = self
            .world
            .set_property(terrain, "Water", Value::Bool(water));
        let _ = self
            .world
            .set_property(terrain, "WaterLevel", Value::Number(level));
    }

    /// Puts the flood back as it was before Fill the low ground's preview.
    pub(in crate::app) fn cancel_fill_preview(&mut self) {
        if let Some(preview) = self.terrain.fill_preview.take() {
            let (water, level) = preview.before;
            self.show_fill(preview.terrain, water, level);
        }
    }

    /// Keeps Fill the low ground's preview as one undo step.
    pub(in crate::app) fn keep_fill(&mut self) {
        let Some(preview) = self.terrain.fill_preview else {
            return;
        };
        self.cancel_fill_preview();
        let FillPreview {
            terrain,
            level,
            share,
            ..
        } = preview;
        let Some(instance) = self.world.get(terrain) else {
            return;
        };
        let name = instance.name().to_owned();
        self.change(
            terrain,
            Field::Property("Water"),
            format!("Fill the Low Ground of {name}"),
            vec![
                Edit::Property("Water", Value::Bool(true)),
                Edit::Property("WaterLevel", Value::Number(f64::from(level))),
            ],
        );
        let share = (share * 100.0).round();
        let more = if share > MOST_GROUND * 100.0 {
            " For a lake in one place, use Paint a pond or lake instead."
        } else {
            ""
        };
        self.output.info(format!(
            "The low ground of {name} is under water up to Y {level:.1}, {share}% of the terrain. Change the level under Water already there.{more}"
        ));
    }

    /// Drops the preview when it's no longer shown: the studio put away or
    /// on another step, a tool picked, a game started, or the flood
    /// changed some other way (undo), when it's left as it is.
    pub(in crate::app) fn settle_fill_preview(&mut self) {
        let Some(preview) = self.terrain.fill_preview else {
            return;
        };
        let still = self.world.get(preview.terrain).is_some_and(|instance| {
            instance.property("Water").and_then(Value::as_bool) == Some(true)
                && instance.property("WaterLevel").and_then(Value::as_number)
                    == Some(f64::from(preview.level))
        });
        if !still {
            self.terrain.fill_preview = None;
            return;
        }
        let shown = self.terrain.shown
            && self.terrain.tool.is_none()
            && self.terrain.tab() == crate::terrain_studio::StudioTab::Water
            && self.terrain.target == Some(preview.terrain)
            && !self.playing();
        if !shown {
            self.cancel_fill_preview();
        }
    }

    /// Takes away all of `terrain`'s painted water (ponds, lakes and
    /// rivers' water; their beds stay dug) as one undo step.
    pub(in crate::app) fn clear_painted_water(&mut self, terrain: InstanceId) {
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        if !data.has_water() {
            return;
        }
        let (size_x, size_z) = data.size();
        let rect = axcenity_core::SampleRect::new(0, 0, size_x, size_z);
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, rect);
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        data.water_mut_in(rect).fill(axcenity_core::NO_WATER);
        let Some(edit) = self
            .world
            .terrain(terrain)
            .and_then(|data| recorder.finish(data))
        else {
            return;
        };
        let fields = history::snapshot(&self.world, terrain);
        self.history.record_terrain(
            &mut self.world,
            terrain,
            "Remove Painted Water".to_owned(),
            TerrainChange::Stroke(edit),
            fields.clone(),
            fields,
        );
    }

    /// Lets go of the points clicked. True if there were some (so Esc did
    /// something).
    pub(super) fn cancel_river(&mut self) -> bool {
        self.river_view.ghost = None;
        self.terrain.river.earth = None;
        self.river_view.key.clear();
        let had = !self.terrain.river.points.is_empty();
        self.terrain.river.points.clear();
        had
    }

    /// The River tool's river on `terrain`, through its points and then
    /// `next`: spreading into the terrain's flood, its edge painted with
    /// the layer picked.
    pub(super) fn river_on(&self, terrain: InstanceId, next: Option<Vec3>) -> River {
        let tool = &self.terrain.river;
        let mut made = tool.river_to(next);
        made.flood = flood_of(&self.world, terrain);
        made.edge = tool.edge.layer(&self.world, terrain).map(|(slot, _)| slot);
        made.stones = tool.edge.stones(&self.world, terrain, made.edge);
        made
    }

    /// Works the preview out again if what it shows changed.
    fn refresh_river_ghost(&mut self, terrain: InstanceId) {
        if self.terrain.river.points.is_empty() {
            self.river_view.ghost = None;
            self.river_view.key.clear();
            self.terrain.river.earth = None;
            return;
        }
        let made = self.river_on(terrain, self.river_view.hover);
        let tool = &self.terrain.river;
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain).cloned() else {
            return;
        };
        let key = format!(
            "{:?}{:?}{:?}{:?}{:?}{}{}",
            tool.points,
            made.line,
            (made.width, made.depth, made.sides.side_slope),
            (made.flood, made.edge, made.stones),
            (placement.position, placement.size),
            data.uid(),
            data.revision()
        );
        if key == self.river_view.key {
            return;
        }
        self.river_view.key = key;
        let ghost = river_ghost(tool, &made, &data, &placement);
        self.terrain.river.earth = ghost.earth;
        self.river_view.ghost = Some(ghost);
    }
}

/// Why `planned` (of `made`) would dig no river to see, if it wouldn't:
/// off the terrain, or no earth moved and no new water (2026-12-30
/// beginner's walk: one drawn inside a lake added a "Dig River" step that
/// changed nothing).
fn digs_nothing(
    planned: &RiverPlan,
    made: &River,
    data: &TerrainData,
    placement: &Placement,
) -> Option<&'static str> {
    let on = |p: Vec2| placement.ground_y(data, p.x, p.y).is_some();
    let ends_on =
        made.line.first().is_some_and(|&p| on(p)) && made.line.last().is_some_and(|&p| on(p));
    if !planned.any() && !ends_on {
        return Some("Off the terrain: click on the ground");
    }
    if planned.ground.cut + planned.ground.fill >= 1.0 || !planned.water.is_empty() {
        return None;
    }
    Some(if planned.head.is_some() || planned.mouth.is_some() {
        "It's all in water already: start at the water's edge and click out over the land"
    } else {
        "Too short to dig: click further along"
    })
}

/// The preview of `made` (the River tool's points and the mouse) on `data`.
pub(super) fn river_ghost(
    tool: &RiverTool,
    made: &River,
    data: &TerrainData,
    placement: &Placement,
) -> TerrainGhost {
    let points: Vec<Vec3> = tool.points.clone();
    if made.line.len() < 2 || made.length() < river::NARROWEST {
        return TerrainGhost {
            points,
            label: "Click along where the river runs".to_owned(),
            fits: true,
            ..TerrainGhost::default()
        };
    }
    let planned = river::plan(data, placement, made);
    if let Some(why) = digs_nothing(&planned, made, data, placement) {
        return TerrainGhost {
            points,
            label: why.to_owned(),
            fits: false,
            ..TerrainGhost::default()
        };
    }
    // The bank tops along the water, a point every few units.
    let banks: Vec<Vec3> = thinned(&planned.surface, 6)
        .into_iter()
        .map(|p| p + Vec3::Y * BANK)
        .collect();
    let halves = thinned(&planned.halves, 6);
    let (left, right) = reach_sides(&planned, &banks, &halves, data, placement);
    let label = river_label(made, &planned);
    // Drawn on the ground, kept to the terrain's edge.
    let (low, high) = (
        Vec2::new(placement.position.x, placement.position.z)
            - Vec2::new(placement.size.x, placement.size.z) / 2.0,
        Vec2::new(placement.position.x, placement.position.z)
            + Vec2::new(placement.size.x, placement.size.z) / 2.0,
    );
    let ground = |p: Vec3| {
        let (x, z) = (p.x.clamp(low.x, high.x), p.z.clamp(low.y, high.y));
        let y = placement.ground_y(data, x, z).unwrap_or(p.y);
        Vec3::new(x, y, z)
    };
    let reaches = left
        .iter()
        .zip(&halves)
        .chain(right.iter().zip(&halves))
        .any(|(side, half)| side - half > 0.5);
    TerrainGhost {
        outline: strip_outline(&banks, &halves, &halves),
        reach: if reaches {
            strip_outline(&banks, &left, &right)
                .into_iter()
                .map(ground)
                .collect()
        } else {
            Vec::new()
        },
        points,
        fits: planned.ground.out_of_range == 0,
        label: if planned.ground.out_of_range > 0 {
            format!("{label}: past the terrain's top or bottom, so it would stop there")
        } else {
            label
        },
        convex: false,
        earth: Some((planned.ground.cut, planned.ground.fill)),
    }
}

/// The river's size and slope: how long and wide, and how far it falls.
fn river_label(made: &River, planned: &RiverPlan) -> String {
    let length = made.length();
    let size = format!(
        "{} long × {} wide",
        length_label(length),
        length_label(made.width.max(river::NARROWEST))
    );
    if planned.fall < 0.05 {
        format!("{size} · level")
    } else {
        format!(
            "{size} · falls {}, {}",
            length_label(planned.fall),
            side_text(length / planned.fall)
        )
    }
}

#[cfg(test)]
#[path = "rivers_tests.rs"]
mod tests;

/// Where a piece stands, seen from above: a part's Position, or a model's
/// first part's.
fn piece_spot(world: &World, id: InstanceId) -> Option<Vec3> {
    let instance = world.get(id)?;
    if let Some(at) = instance.property("Position").and_then(Value::as_vector3) {
        return Some(Vec3::new(at.x, at.y, at.z));
    }
    instance
        .children()
        .iter()
        .find_map(|&child| piece_spot(world, child))
}

/// Samples from painted water that Fill the low ground leaves out as the
/// water's own bank: a dug pond's reaches 1.25 samples out.
const PAINTED_REACH: usize = 2;

/// Whether each sample of `data` (row by row) is within `reach` samples of
/// a cell of painted water.
fn by_painted_water(data: &TerrainData, reach: usize) -> Vec<bool> {
    let (size_x, size_z) = data.size();
    let wet = |x: usize, z: usize| data.water_at(x, z).is_some();
    // Along X, then along Z: a square `reach` samples round each cell.
    let mut along = vec![false; size_x * size_z];
    for z in 0..size_z {
        for x in 0..size_x {
            let from = x.saturating_sub(reach + 1);
            along[z * size_x + x] = (from..=(x + reach).min(size_x - 1)).any(|cx| wet(cx, z));
        }
    }
    let mut by = vec![false; size_x * size_z];
    for z in 0..size_z {
        for x in 0..size_x {
            let from = z.saturating_sub(reach + 1);
            by[z * size_x + x] =
                (from..=(z + reach).min(size_z - 1)).any(|cz| along[cz * size_x + x]);
        }
    }
    by
}
