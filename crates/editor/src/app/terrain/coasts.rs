//! The Coast tool in the viewport (`terrain::coast`): click along the
//! water's edge, then double-click (a second click on the last point) or
//! press Enter to shape it as a beach, a cliff or a quay. Until then a
//! blue outline shows the band it shapes up to the mouse, land side and
//! water side, with its kind and size by the cursor; red with the reason
//! when it can't be made. One undo step each; the tool stays armed.

use axcenity_terrain::coast::{self, Coast, CoastPlan, Shore};

use super::grading::{length_label, volume_label};
use super::rivers::{flood_of, strip_outline, thinned};
use super::*;
use crate::terrain_studio::{CoastTool, TerrainStudio, shore_label};
use crate::viewport::TerrainGhost;

/// A click this near the last point (units, seen from above) finishes the
/// coast instead of adding a point: the second click of a double-click.
const SAME_POINT: f32 = 1.5;

/// What the Coast tool is showing, kept between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct CoastView {
    /// The ground under the mouse.
    pub hover: Option<Vec3>,
    /// What the preview was worked out from, and the preview.
    pub key: String,
    pub ghost: Option<TerrainGhost>,
}

impl CoastView {
    /// The preview to draw while `studio`'s Coast tool has points down.
    pub(in crate::app) fn shown(&self, studio: &TerrainStudio) -> Option<&TerrainGhost> {
        (studio.tool == Some(TerrainTool::Coast) && !studio.coast.points.is_empty())
            .then_some(self.ghost.as_ref())
            .flatten()
    }
}

impl CoastTool {
    /// The coast through the points so far and then `next` (the mouse),
    /// at `water`.
    pub(super) fn coast_to(&self, next: Option<Vec3>, water: f32) -> Coast {
        let line = self
            .points
            .iter()
            .chain(next.as_ref())
            .map(|p| Vec2::new(p.x, p.z))
            .collect();
        let mut made = Coast::new(line, self.shore, water);
        made.width = self.width;
        made.height = self.height;
        made
    }
}

/// Why a coast can't be shaped, if it can't.
fn trouble(planned: &CoastPlan, curve_points: usize) -> Option<&'static str> {
    if !planned.any() {
        return Some("Off the terrain: click on the ground");
    }
    // Most of the way, the ground on the water's side stands over its top.
    if planned.backwards * 2 > curve_points.saturating_sub(1) {
        return Some("The ground is high on both sides: click along the water's edge");
    }
    None
}

impl EditorApp {
    /// The mouse over the terrain while the Coast tool is held: hover
    /// updates the preview, a click adds a point, and a click on the last
    /// point shapes the coast.
    pub(super) fn coast_pointer(&mut self, terrain: InstanceId, pointer: TerrainPointer) {
        self.coast_view.hover = pointer.point;
        if pointer.pressed
            && let Some(point) = pointer.point
        {
            let again = self.terrain.coast.points.last().is_some_and(|last| {
                Vec2::new(point.x - last.x, point.z - last.z).length() < SAME_POINT
            });
            if again {
                self.finish_coast(terrain);
            } else {
                self.terrain.coast.points.push(point);
            }
        }
        self.refresh_coast_ghost(terrain);
    }

    /// The Coast tool's coast on `terrain`, through its points and then
    /// `next`, at the terrain's sea level: `None` while its Water is off.
    pub(super) fn coast_on(&self, terrain: InstanceId, next: Option<Vec3>) -> Option<Coast> {
        let water = flood_of(&self.world, terrain)?;
        let tool = &self.terrain.coast;
        let mut made = tool.coast_to(next, water);
        made.paint = tool.paint_layer(&self.world, terrain).map(|(slot, _)| slot);
        Some(made)
    }

    /// Shapes the coast through the points clicked as one undo step, and
    /// waits for the next one's first point.
    pub(super) fn finish_coast(&mut self, terrain: InstanceId) {
        let made = self.coast_on(terrain, None);
        if self.terrain.coast.points.len() < 2 {
            return;
        }
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let Some(made) = made else {
            self.output.warning(
                "This terrain has no sea, so no coast was shaped: turn its Water on and set its Water Level first.",
            );
            return;
        };
        let planned = coast::plan(data, &placement, &made);
        self.terrain.coast.points.clear();
        self.terrain.coast.earth = None;
        self.coast_view.key.clear();
        self.coast_view.ghost = None;
        if let Some(why) = trouble(&planned, planned.curve.len()) {
            self.output.warning(format!("{why}. Nothing was shaped."));
            return;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.rect());
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        coast::write(data, &planned);
        let Some(edit) = self
            .world
            .terrain(terrain)
            .and_then(|data| recorder.finish(data))
        else {
            return;
        };
        let fields = history::snapshot(&self.world, terrain);
        let label = match made.shore {
            Shore::Beach => "Shape Beach",
            Shore::Cliff => "Shape Cliff",
            Shore::Quay => "Shape Quay",
        };
        self.history.record_terrain(
            &mut self.world,
            terrain,
            label.to_owned(),
            TerrainChange::Stroke(edit),
            fields.clone(),
            fields,
        );
        self.output.info(format!(
            "{}: {} long, {} dug, {} built up.",
            shore_label(made.shore),
            length_label(planned.length),
            volume_label(planned.ground.cut),
            volume_label(planned.ground.fill),
        ));
    }

    /// Lets go of the points clicked. True if there were some (so Esc did
    /// something).
    pub(super) fn cancel_coast(&mut self) -> bool {
        self.coast_view.ghost = None;
        self.terrain.coast.earth = None;
        self.coast_view.key.clear();
        let had = !self.terrain.coast.points.is_empty();
        self.terrain.coast.points.clear();
        had
    }

    /// Works the preview out again if what it shows changed.
    fn refresh_coast_ghost(&mut self, terrain: InstanceId) {
        if self.terrain.coast.points.is_empty() {
            self.coast_view.ghost = None;
            self.coast_view.key.clear();
            self.terrain.coast.earth = None;
            return;
        }
        let made = self.coast_on(terrain, self.coast_view.hover);
        let tool = &self.terrain.coast;
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain).cloned() else {
            return;
        };
        let key = format!(
            "{:?}{:?}{:?}{}{}",
            tool.points,
            made,
            (placement.position, placement.size),
            data.uid(),
            data.revision()
        );
        if key == self.coast_view.key {
            return;
        }
        self.coast_view.key = key;
        let ghost = coast_ghost(tool, made.as_ref(), &data, &placement);
        self.terrain.coast.earth = ghost.earth;
        self.coast_view.ghost = Some(ghost);
    }
}

/// The preview of `made` (the Coast tool's points and the mouse; `None`
/// with no sea) on `data`.
pub(super) fn coast_ghost(
    tool: &CoastTool,
    made: Option<&Coast>,
    data: &TerrainData,
    placement: &Placement,
) -> TerrainGhost {
    let points: Vec<Vec3> = tool.points.clone();
    let Some(made) = made else {
        return TerrainGhost {
            points,
            label: "No sea: turn the terrain's Water on first".to_owned(),
            fits: false,
            ..TerrainGhost::default()
        };
    };
    if made.line.len() < 2 {
        return TerrainGhost {
            points,
            label: "Click along the water's edge".to_owned(),
            fits: true,
            ..TerrainGhost::default()
        };
    }
    let planned = coast::plan(data, placement, made);
    if let Some(why) = trouble(&planned, planned.curve.len()) {
        return TerrainGhost {
            points,
            label: why.to_owned(),
            fits: false,
            ..TerrainGhost::default()
        };
    }
    // The band on the water's level, land side and water side, a point
    // every few units.
    let line: Vec<Vec3> = thinned(&planned.curve, 3)
        .into_iter()
        .map(|p| Vec3::new(p.x, made.water, p.y))
        .collect();
    let (inland, out) = made.band();
    let (left, right) = if planned.water_left {
        (out, inland)
    } else {
        (inland, out)
    };
    let label = coast_label(made, &planned);
    TerrainGhost {
        outline: strip_outline(&line, &vec![left; line.len()], &vec![right; line.len()]),
        points,
        fits: planned.ground.out_of_range == 0,
        label: if planned.ground.out_of_range > 0 {
            format!("{label}: past the terrain's top or bottom, so it would stop there")
        } else {
            label
        },
        convex: false,
        earth: Some((planned.ground.cut, planned.ground.fill)),
        ..TerrainGhost::default()
    }
}

/// The coast's kind and size.
fn coast_label(made: &Coast, planned: &CoastPlan) -> String {
    let length = length_label(planned.length);
    match made.shore {
        Shore::Beach => format!(
            "{} · {length} long × {} wide",
            shore_label(made.shore),
            length_label(made.width)
        ),
        Shore::Cliff => format!(
            "{} · {length} long × {} high",
            shore_label(made.shore),
            length_label(made.height)
        ),
        Shore::Quay => format!("{} · {length} long", shore_label(made.shore)),
    }
}

#[cfg(test)]
#[path = "coasts_tests.rs"]
mod tests;
