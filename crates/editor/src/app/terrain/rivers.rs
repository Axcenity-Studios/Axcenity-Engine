//! The River tool in the viewport (`terrain::river`): click along where a
//! river runs, then double-click (a second click on the last point) or
//! press Enter to dig it. Until then a blue outline shows its banks up to
//! the mouse, with its length, fall and the earth it moves by the cursor;
//! red when it can't be made. One undo step each; the tool stays armed.

use axcenity_terrain::river::{self, BANK, River, RiverPlan};

use super::grading::{length_label, volume_label};
use super::*;
use crate::terrain_studio::{RiverTool, TerrainStudio};
use crate::viewport::TerrainGhost;

/// A click this near the last point (units, seen from above) finishes the
/// river instead of adding a point: the second click of a double-click.
const SAME_POINT: f32 = 1.5;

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

/// The outline of a strip `half` units either side of `line` (world, each
/// point at the height to draw it), as a closed line.
fn strip_outline(line: &[Vec3], half: f32) -> Vec<Vec3> {
    if line.len() < 2 {
        return Vec::new();
    }
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    // Each point's sideways direction, between its two segments' (a mitre,
    // kept from growing too long at sharp bends).
    let across: Vec<Vec2> = (0..line.len())
        .map(|i| {
            let before = flat(line[i]) - flat(line[i.saturating_sub(1)]);
            let after = flat(line[(i + 1).min(line.len() - 1)]) - flat(line[i]);
            let along =
                (before.normalize_or_zero() + after.normalize_or_zero()).normalize_or_zero();
            let side = Vec2::new(-along.y, along.x);
            let one = Vec2::new(-after.y, after.x).normalize_or_zero();
            let one = if one == Vec2::ZERO {
                Vec2::new(-before.y, before.x).normalize_or_zero()
            } else {
                one
            };
            side / side.dot(one).abs().max(0.5)
        })
        .collect();
    let lift = Vec3::Y * 0.08;
    let mut points: Vec<Vec3> = line
        .iter()
        .zip(&across)
        .map(|(&p, &a)| p + Vec3::new(a.x, 0.0, a.y) * half + lift)
        .collect();
    points.extend(
        line.iter()
            .zip(&across)
            .rev()
            .map(|(&p, &a)| p - Vec3::new(a.x, 0.0, a.y) * half + lift),
    );
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// Every `step`th point of `line`, and its last.
fn thinned(line: &[Vec3], step: usize) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = line.iter().step_by(step.max(1)).copied().collect();
    if let Some(&last) = line.last()
        && out.last() != Some(&last)
    {
        out.push(last);
    }
    out
}

/// How far, seen from above, `at` is from `line`.
fn distance_to(line: &[Vec2], at: Vec2) -> f32 {
    line.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let along = b - a;
            let t = if along.length_squared() > 1e-12 {
                ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a + along * t).distance(at)
        })
        .fold(f32::INFINITY, f32::min)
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
        let made = self.terrain.river.river_to(None);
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
        self.river_view.key.clear();
        self.river_view.ghost = None;
        if !planned.any() {
            self.output
                .warning("The river runs off the terrain, so nothing was dug.");
            return;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.rect());
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        river::write(data, &planned);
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
            "Dig River".to_owned(),
            TerrainChange::Stroke(edit),
            fields.clone(),
            fields,
        );
        self.output.info(format!(
            "River: {} long, falls {}, {} dug, {} built up.",
            length_label(made.length()),
            length_label(planned.fall),
            volume_label(planned.ground.cut),
            volume_label(planned.ground.fill),
        ));
    }

    /// Lets go of the points clicked. True if there were some (so Esc did
    /// something).
    pub(super) fn cancel_river(&mut self) -> bool {
        self.river_view.ghost = None;
        self.river_view.key.clear();
        let had = !self.terrain.river.points.is_empty();
        self.terrain.river.points.clear();
        had
    }

    /// Works the preview out again if what it shows changed.
    fn refresh_river_ghost(&mut self, terrain: InstanceId) {
        let tool = &self.terrain.river;
        if tool.points.is_empty() {
            self.river_view.ghost = None;
            self.river_view.key.clear();
            return;
        }
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain).cloned() else {
            return;
        };
        let key = format!(
            "{:?}{:?}{}{}{}{}{}",
            tool.points,
            self.river_view.hover,
            tool.width,
            tool.depth,
            tool.bank_slope,
            data.uid(),
            data.revision()
        );
        if key == self.river_view.key {
            return;
        }
        self.river_view.key = key;
        let made = tool.river_to(self.river_view.hover);
        self.river_view.ghost = Some(river_ghost(tool, &made, &data, &placement));
    }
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
    if !planned.any() {
        return TerrainGhost {
            points,
            label: "Off the terrain: click on the ground".to_owned(),
            fits: false,
            ..TerrainGhost::default()
        };
    }
    let half = made.width.max(river::NARROWEST) / 2.0;
    // The bank tops along the water, a point every few units.
    let banks: Vec<Vec3> = thinned(&planned.surface, 6)
        .into_iter()
        .map(|p| p + Vec3::Y * BANK)
        .collect();
    let reach = farthest_change(&planned, &banks, half, data, placement);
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
    TerrainGhost {
        outline: strip_outline(&banks, half),
        reach: if reach > 0.5 {
            strip_outline(&banks, half + reach)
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

fn river_label(made: &River, planned: &RiverPlan) -> String {
    format!(
        "{} long · falls {} · dig {} · build up {}",
        length_label(made.length()),
        length_label(planned.fall),
        volume_label(planned.ground.cut),
        volume_label(planned.ground.fill),
    )
}

/// How far past its banks `planned` changes the ground, at most.
fn farthest_change(
    planned: &RiverPlan,
    banks: &[Vec3],
    half: f32,
    data: &TerrainData,
    placement: &Placement,
) -> f32 {
    let line: Vec<Vec2> = banks.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    let (size_x, _) = data.size();
    planned
        .ground
        .changes
        .iter()
        .map(|&(index, _)| {
            let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
            distance_to(&line, placement.to_world_xz(data, grid)) - half
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "rivers_tests.rs"]
mod tests;
