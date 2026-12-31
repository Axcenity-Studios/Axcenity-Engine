//! The Coast tool in the viewport (`terrain::coast`): click along the
//! water's edge, then double-click (a second click on the last point) or
//! press Enter to shape it as a beach, a cliff or a quay. Until then a
//! blue outline shows the band it shapes up to the mouse, land side and
//! water side, with its kind and size by the cursor; red with the reason
//! when it can't be made. One undo step each; the tool stays armed.
//!
//! On a terrain with no water yet it makes the sea too (`terrain::sea`,
//! 2026-12-30 beginner's walk: Coast was greyed until Fill the low ground,
//! which drowned a flat terrain whole): the land on one side of the line
//! is lowered under a new water level and the flood turned on there, in
//! the same undo step, the sea's side shown dashed until then.

use axcenity_terrain::coast::{self, Coast, CoastPlan, Shore};
use axcenity_terrain::sea::{self, NewSea};

use super::grading::{length_label, volume_label};
use super::rivers::{flood_of, strip_outline, thinned};
use super::water_looks;
use super::*;
use crate::terrain_studio::{CoastTool, TerrainStudio, no_sea, shore_label};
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
    /// `next`, at the terrain's sea level, or at a new sea's when it has
    /// no water yet ([`EditorApp::new_sea_on`]): `None` with neither.
    pub(super) fn coast_on(&self, terrain: InstanceId, next: Option<Vec3>) -> Option<Coast> {
        let water = match self.new_sea_on(terrain, next) {
            Some(sea) => sea.water,
            None => flood_of(&self.world, terrain)?,
        };
        let tool = &self.terrain.coast;
        let mut made = tool.coast_to(next, water);
        made.paint = tool.paint_layer(&self.world, terrain).map(|(slot, _)| slot);
        made.foot_paint = tool.foot_layer(&self.world, terrain);
        Some(made)
    }

    /// Whether `terrain` has no water yet ([`no_sea`]).
    pub(super) fn has_no_sea(&self, terrain: InstanceId) -> bool {
        no_sea(&self.world, terrain)
    }

    /// The sea the Coast tool's line through its points and `next` makes
    /// on `terrain` with no water yet, its lowering kept off the land an
    /// earlier cliff's blocks stand on: `None` when it has water, or the
    /// line makes none.
    pub(super) fn new_sea_on(&self, terrain: InstanceId, next: Option<Vec3>) -> Option<NewSea> {
        if !self.has_no_sea(terrain) {
            return None;
        }
        let placement = self.world.get(terrain).and_then(Placement::of)?;
        let data = self.world.terrain(terrain)?;
        let tool = &self.terrain.coast;
        let line: Vec<Vec2> = tool
            .points
            .iter()
            .chain(next.as_ref())
            .map(|p| Vec2::new(p.x, p.z))
            .collect();
        let mut made = sea::plan(data, &placement, &line, tool.swap_sea)?;
        let kept = self.kept_cliffs(&line, 0.0);
        if !kept.is_empty() {
            let heights = data.heights();
            made.ground.changes.retain_mut(|(index, height)| {
                let share = coast::kept_share(data, &placement, &kept, *index);
                *height += (heights[*index] - *height) * share;
                share < 1.0
            });
        }
        Some(made)
    }

    /// Lowers the ground under `made` and turns `terrain`'s flood on at its
    /// level, without an undo step (the coast's, which follows).
    fn dig_new_sea(&mut self, terrain: InstanceId, made: &NewSea) {
        if let Some(data) = self.world.terrain_mut(terrain) {
            axcenity_terrain::grade::write(data, &made.ground);
        }
        let _ = self.world.set_property(terrain, "Water", Value::Bool(true));
        let _ =
            self.world
                .set_property(terrain, "WaterLevel", Value::Number(f64::from(made.water)));
    }

    /// Shapes the coast through the points clicked as one undo step, and
    /// waits for the next one's first point. A painted beach on a terrain
    /// with none of its sand or shingle adds that layer in the same step.
    pub(super) fn finish_coast(&mut self, terrain: InstanceId) {
        if self.terrain.coast.points.len() < 2 {
            return;
        }
        let adds = self.terrain.coast.layer_to_add(&self.world, terrain);
        let rocks = self.terrain.coast.rocks && self.terrain.coast.shore == Shore::Cliff;
        let before = self.world.clone();
        if let Some(made) = self.new_sea_on(terrain, None) {
            // The sea first, so the coast finds its water on the lowered
            // side; all of it one step.
            self.dig_new_sea(terrain, &made);
            self.finish_coast_in_world(terrain, adds.as_ref(), rocks, before);
            if self
                .history
                .undo_label()
                .is_some_and(|label| label.starts_with("Shape"))
            {
                self.output.info(format!(
                    "Made a sea at Y {:.1} on {:.0}% of the terrain, the ground there lowered up to {} under it.",
                    made.water,
                    made.share * 100.0,
                    length_label(made.ground.deepest_cut),
                ));
            }
        } else if (adds.is_some() || rocks) && flood_of(&self.world, terrain).is_some() {
            self.finish_coast_in_world(terrain, adds.as_ref(), rocks, before);
        } else {
            self.finish_coast_shaping(terrain);
        }
    }

    /// Shapes (and paints) the coast through the points clicked with the
    /// terrain's layers as they are, as one step: the coast and what was
    /// done, if anything was.
    fn finish_coast_shaping(&mut self, terrain: InstanceId) -> Option<(Coast, CoastPlan)> {
        let made = self.coast_on(terrain, None);
        let placement = self.world.get(terrain).and_then(Placement::of)?;
        let data = self.world.terrain(terrain)?;
        let Some(made) = made else {
            self.output.warning(
                "This terrain has no sea, so no coast was shaped: turn its Water on and set its Water Level first.",
            );
            return None;
        };
        let mut planned = coast::plan(data, &placement, &made);
        // The land an earlier cliff's blocks stand on beside it stays.
        let kept = self.kept_cliffs(&planned.curve, super::coast_rocks::land_reach(&made));
        let data = self.world.terrain(terrain)?;
        coast::keep(&mut planned, data, &placement, &kept);
        self.terrain.coast.points.clear();
        self.terrain.coast.earth = None;
        self.coast_view.key.clear();
        self.coast_view.ghost = None;
        if let Some(why) = trouble(&planned, planned.curve.len()) {
            self.output.warning(format!("{why}. Nothing was shaped."));
            return None;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.rect());
        let data = self.world.terrain_mut(terrain)?;
        coast::write(data, &planned);
        let edit = self
            .world
            .terrain(terrain)
            .and_then(|data| recorder.finish(data))?;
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
        Some((made, planned))
    }

    /// [`EditorApp::finish_coast`] when it changes more than the terrain:
    /// adds `preset`'s layer first (a beach on a terrain with none of its
    /// ground), shapes and paints the coast, stands a cliff's rocks on it
    /// with `rocks`, and records them all, with whatever changed since
    /// `before` (a new sea), as one step (or puts everything back to
    /// `before` if nothing was shaped).
    fn finish_coast_in_world(
        &mut self,
        terrain: InstanceId,
        preset: Option<&LayerPreset>,
        rocks: bool,
        before: World,
    ) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        let height = self
            .world
            .get(terrain)
            .and_then(|t| t.property("Size"))
            .and_then(Value::as_vector3)
            .map_or(128.0, |size| size.y);
        let room = materials::layers(&self.world, terrain).len() < MAX_TERRAIN_LAYERS;
        let layer = preset.and_then(|preset| {
            room.then(|| new_layer(&mut self.world, folder.as_deref(), terrain, preset, height))
                .flatten()
        });
        if let Some(layer) = layer {
            let index = self.world.get(terrain).map_or(0, |t| t.children().len());
            let place = history::Place {
                parent: terrain,
                index,
            };
            let _ = history::put(&mut self.world, layer, Some(place));
        } else if let Some(preset) = preset {
            self.output.warning(format!(
                "A terrain draws up to {MAX_TERRAIN_LAYERS} layers, so no {} layer was added and the beach isn't painted.",
                preset.name
            ));
        }
        let steps = self.history.top_step();
        let shaped = self.finish_coast_shaping(terrain);
        let (Some((made, planned)), false) = (shaped, self.history.top_step() == steps) else {
            // Nothing was shaped, so the layer goes again.
            self.world = before;
            return;
        };
        if rocks {
            let stood = self.stand_cliff_rocks(terrain, &made, &planned);
            if stood > 0 {
                self.output.info(format!(
                    "Built the cliff's face from {stood} rock blocks (Workspace > {}).",
                    super::coast_rocks::CLIFF_ROCKS
                ));
            }
        }
        // Beside photographs of a beach, the default's shallows went from
        // sand to a brown-purple, where a sea's go pale green, then deep
        // green (2026-12-29).
        if water_looks::preset_if_default(&mut self.world, terrain, water_looks::COASTAL) {
            self.output.info(
                "Gave the sea the Coastal Sea preset's green-blue colour and depth tint (it had the default look).",
            );
        }
        // One step that undoes the shaping and the new layer together.
        let label = self
            .history
            .undo_label()
            .unwrap_or("Shape Beach")
            .to_owned();
        self.history.discard_top(&mut self.world);
        self.history.record_world(&mut self.world, label, before);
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
            "{:?}{:?}{:?}{}{}{}",
            tool.points,
            made,
            (placement.position, placement.size),
            data.uid(),
            data.revision(),
            tool.swap_sea,
        );
        if key == self.coast_view.key {
            return;
        }
        self.coast_view.key = key;
        let new_sea = self.new_sea_on(terrain, self.coast_view.hover);
        let tool = &self.terrain.coast;
        let ghost = match new_sea {
            Some(sea) => sea_ghost(tool, made.as_ref(), &sea, (*data).clone(), &placement),
            None => coast_ghost(tool, made.as_ref(), &data, &placement),
        };
        self.terrain.coast.earth = ghost.earth;
        self.coast_view.ghost = Some(ghost);
    }
}

/// The preview of a coast that makes `sea` first: the coast's band on the
/// ground with the sea dug, and the sea's side dashed round on the water.
fn sea_ghost(
    tool: &CoastTool,
    made: Option<&Coast>,
    sea: &NewSea,
    mut data: TerrainData,
    placement: &Placement,
) -> TerrainGhost {
    // The sea's outline lies on the ground as it is now, every couple of
    // units, so the ground doesn't hide it (at the sea's level it was under
    // the land it lowers).
    let mut reach = Vec::new();
    let corners = sea.outline.len();
    for (i, &from) in sea.outline.iter().enumerate() {
        let to = sea.outline[(i + 1) % corners];
        let steps = ((to - from).length() / 2.0).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let at = from.lerp(to, step as f32 / steps as f32);
            let ground = placement.ground_y(&data, at.x, at.y).unwrap_or(sea.water);
            reach.push(Vec3::new(at.x, ground.max(sea.water) + 0.1, at.y));
        }
    }
    axcenity_terrain::grade::write(&mut data, &sea.ground);
    let mut ghost = coast_ghost(tool, made, &data, placement);
    ghost.reach = reach;
    if ghost.fits {
        ghost.label = format!(
            "New sea on the dashed side ({:.0}% of the terrain) · {}",
            sea.share * 100.0,
            ghost.label
        );
        if let Some((cut, fill)) = ghost.earth {
            ghost.earth = Some((cut + sea.ground.cut, fill));
        }
    }
    ghost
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
