//! The Scatter pane's Single and Fill (the tools plan's step 11): a click
//! places one of the palette's items where it is, standing on the ground,
//! and Fill's clicks draw an outline that, closed, is filled with the
//! palette's mix at its density. Each is one undo step ("Place Oak",
//! "Fill 120 Items"). Their ghost (`viewport/ghost.rs`) shows the item a
//! click would place, blue, or why it can't be, red; and Fill's outline.

use axcenity_locale::tr;
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{
    EditRecorder, NotPlaced, Operation, Scatter, footprint, scatter_fill, scatter_fill_rect,
    scatter_one,
};

use super::*;
use crate::scatter_pane::ScatterMode;
use crate::terrain_studio::ActiveStroke;
use crate::viewport::TerrainPointer;
use crate::viewport::ghost::{Ghost, Verdict};

/// How near the first point (units, at least) a click closes Fill's outline.
const CLOSE_REACH: f32 = 1.0;

impl EditorApp {
    /// The palette shown as one placement's settings (Keep off parts
    /// included), with the next seed. `None` without a palette.
    pub(super) fn palette_scatter(&mut self) -> Option<Scatter> {
        let palette = self.scatter.palette()?.clone();
        let keep_out = self.scatter.keep_off_parts.then(|| {
            let sources: Vec<&axcenity_core::FoliageSource> =
                palette.items.iter().map(|item| &item.source).collect();
            self.plants_keep_out(&self.world_parts(), sources)
        });
        let scatter = Scatter {
            items: palette.items,
            // The pane's density is per 100 square units.
            density: palette.density / 100.0,
            spacing: palette.spacing,
            erase: None,
            seed: self.scatter.seed,
            keep_out,
        };
        Some(scatter)
    }

    /// The mouse over the terrain with Single or Fill armed.
    pub(super) fn place_pointer(&mut self, terrain: InstanceId, pointer: TerrainPointer) {
        self.scatter.hover = pointer.point;
        let (true, Some(point)) = (pointer.pressed, pointer.point) else {
            return;
        };
        match self.scatter.mode {
            ScatterMode::Single => self.place_single(terrain, point),
            ScatterMode::Fill => {
                let closes = self.scatter.outline.len() >= 3
                    && self.scatter.outline[0].distance(point) <= self.close_reach();
                if closes {
                    self.fill_outline();
                } else {
                    self.scatter.outline.push(point);
                }
            }
            ScatterMode::Paint => {}
        }
    }

    /// How near the first point a click closes the outline: a little of
    /// its size, at least [`CLOSE_REACH`].
    fn close_reach(&self) -> f32 {
        let outline = &self.scatter.outline;
        let span = outline
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
                (low.min(*p), high.max(*p))
            });
        ((span.1 - span.0).length() * 0.04).max(CLOSE_REACH)
    }

    fn scatter_ground(
        &self,
        terrain: InstanceId,
    ) -> Option<(&axcenity_core::TerrainData, Placement)> {
        Some((
            self.world.terrain(terrain)?,
            self.world.get(terrain).and_then(Placement::of)?,
        ))
    }

    /// One item where `point` is, as one undo step; or why not, in Output.
    pub(super) fn place_single(&mut self, terrain: InstanceId, point: Vec3) {
        let Some(scatter) = self.palette_scatter() else {
            return;
        };
        let at = Vec2::new(point.x, point.z);
        let Some((data, placement)) = self.scatter_ground(terrain) else {
            return;
        };
        let instance = match scatter_one(data, &placement, &scatter, at) {
            Ok(instance) => instance,
            Err(why) => {
                self.output.info(format!(
                    "{}: {}",
                    tr("Can't place it there"),
                    not_placed(why)
                ));
                return;
            }
        };
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, footprint(data, &placement, at, 1.0));
        let label = format!("Place {}", item_name(&instance.source));
        if let Some(data) = self.world.terrain_mut(terrain) {
            data.foliage_mut().push(instance);
        }
        self.scatter.seed = self.scatter.seed.wrapping_add(1);
        self.record_stroke(ActiveStroke {
            also: Vec::new(),
            added: None,
            terrain,
            operation: Operation::Scatter(scatter),
            stroke: axcenity_terrain::brush::Stroke::new(),
            recorder,
            label,
            once: true,
        });
    }

    /// Fills the outline drawn with the palette, as one undo step, and
    /// starts a new one.
    pub(super) fn fill_outline(&mut self) {
        let outline: Vec<Vec2> = std::mem::take(&mut self.scatter.outline)
            .iter()
            .map(|p| Vec2::new(p.x, p.z))
            .collect();
        let Some(terrain) = self.scatter_terrain() else {
            return;
        };
        if outline.len() < 3 {
            return;
        }
        let Some(scatter) = self.palette_scatter() else {
            return;
        };
        if !scatter.items.iter().any(|item| item.places()) {
            self.output.info(not_placed(NotPlaced::NoItems));
            return;
        }
        let Some((data, placement)) = self.scatter_ground(terrain) else {
            return;
        };
        let before = data.foliage().len();
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, scatter_fill_rect(data, &placement, &outline));
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        scatter_fill(data, &placement, &scatter, &outline);
        let placed = data.foliage().len().saturating_sub(before);
        self.scatter.seed = self.scatter.seed.wrapping_add(1);
        if placed == 0 {
            self.output.info(tr(
                "Nothing was placed: the area is off the terrain, too small, or kept clear by the items' rules.",
            ));
        }
        self.record_stroke(ActiveStroke {
            also: Vec::new(),
            added: None,
            terrain,
            operation: Operation::Scatter(scatter),
            stroke: axcenity_terrain::brush::Stroke::new(),
            recorder,
            label: match placed {
                1 => "Fill 1 Item".to_owned(),
                n => format!("Fill {n} Items"),
            },
            once: true,
        });
    }

    /// Single's ghost (the item a click would place, or why not) and
    /// Fill's outline, while either is armed; nothing otherwise (the
    /// floor plan's ghost owns it then).
    pub(in crate::app) fn update_scatter_ghost(&mut self) {
        if !self.scatter_brushing()
            || self.scatter.decals
            || self.scatter.mode == ScatterMode::Paint
        {
            return;
        }
        let Some(terrain) = self.scatter_terrain() else {
            return;
        };
        let mode = self.scatter.mode;
        let hover = self.scatter.hover;
        let outline = self.scatter.outline.clone();
        // What would be placed: the palette and the seed decide it.
        let scatter = match mode {
            ScatterMode::Single => self.palette_scatter(),
            _ => None,
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        use std::hash::{Hash, Hasher};
        format!(
            "{mode:?}{hover:?}{outline:?}{:?}",
            scatter.as_ref().map(|s| (&s.items, s.seed))
        )
        .hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        let Some((data, placement)) = self.scatter_ground(terrain) else {
            return;
        };
        let assets = &self.assets;
        let ghost = match mode {
            ScatterMode::Single => {
                let (Some(point), Some(scatter)) = (hover, scatter) else {
                    self.viewport.ghost.clear();
                    return;
                };
                single_ghost(data, &placement, assets, &scatter, point)
            }
            _ => fill_ghost(&outline, hover),
        };
        self.viewport
            .ghost
            .update(key, || ghost.map(|ghost| (ghost, None)));
    }
}

/// Why Single placed nothing, in the editor's language.
fn not_placed(why: NotPlaced) -> &'static str {
    match why {
        NotPlaced::NoItems => tr("Turn on an item in the palette first"),
        NotPlaced::OffTerrain => tr("Not on the terrain"),
        NotPlaced::Hole => tr("There's a hole in the ground here"),
        NotPlaced::InPart => tr("Inside a part (turn off Keep off parts to place it anyway)"),
    }
}

/// An item's name for an undo step: a model's file name without its
/// extension.
fn item_name(source: &axcenity_core::FoliageSource) -> String {
    let name = source.name();
    match source {
        axcenity_core::FoliageSource::Model(_) => name
            .rsplit_once('.')
            .map_or(name, |(stem, _)| stem)
            .to_owned(),
        _ => name.to_owned(),
    }
}

/// A ring on the ground round `point`, `radius` across.
fn ring(point: Vec3, radius: f32) -> Vec<Vec3> {
    (0..=24)
        .map(|i| {
            let turn = i as f32 / 24.0 * std::f32::consts::TAU;
            point + Vec3::new(turn.cos() * radius, 0.05, turn.sin() * radius)
        })
        .collect()
}

/// What a Single click at `point` would place, see-through, with a ring
/// round it; red with the reason where it can't.
fn single_ghost(
    data: &axcenity_core::TerrainData,
    placement: &Placement,
    assets: &axcenity_assets::Assets,
    scatter: &Scatter,
    point: Vec3,
) -> Option<Ghost> {
    let at = Vec2::new(point.x, point.z);
    Some(match scatter_one(data, placement, scatter, at) {
        Ok(instance) => Ghost {
            pieces: axcenity_scene::foliage_items(placement, data, assets, &[instance]),
            lines: vec![ring(point, 0.6)],
            ..Ghost::default()
        },
        Err(why) => Ghost {
            verdict: Verdict::Blocked(not_placed(why).to_owned()),
            lines: vec![ring(point, 0.6)],
            anchor: Some(point),
            ..Ghost::default()
        },
    })
}

/// Fill's outline so far, on to the mouse and back to its first point.
fn fill_ghost(outline: &[Vec3], hover: Option<Vec3>) -> Option<Ghost> {
    if outline.is_empty() {
        return None;
    }
    let mut line: Vec<Vec3> = outline.iter().map(|p| *p + Vec3::Y * 0.05).collect();
    if let Some(hover) = hover {
        line.push(hover + Vec3::Y * 0.05);
    }
    if line.len() >= 3 {
        line.push(line[0]);
    }
    let label = (outline.len() >= 3).then(|| {
        (
            outline[0] + Vec3::Y * 0.6,
            tr("Click here to fill").to_owned(),
        )
    });
    Some(Ghost {
        lines: vec![line],
        label,
        ..Ghost::default()
    })
}

#[cfg(test)]
#[path = "scatter_place_tests.rs"]
mod tests;
