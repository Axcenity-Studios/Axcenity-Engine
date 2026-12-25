//! The Tunnel Mouth tool in the viewport (`terrain::mouth`): click at the
//! foot of a slope where a tunnel starts. The mouth's face goes into the
//! hill, uphill from the click, to where there's room over the opening
//! for it ([`axcenity_terrain::mouth::LEAST_COVER`]), and a level cutting
//! runs from the click to it. Before the click a blue outline shows the
//! cutting and the opening at its face, a dashed line where the cutting's
//! sides meet the land, and its size by the cursor; red with the reason
//! when there's no hill to go into. One undo step each; the tool stays
//! armed.

use axcenity_render::glam::{DVec2, DVec3};
use axcenity_terrain::grade;
use axcenity_terrain::mouth::{self, LEAST_COVER, Mouth, MouthCut, OPENING_CLEAR};

use super::grading::{length_label, reach_line, volume_label};
use super::*;
use crate::terrain_studio::{MouthTool, TerrainStudio};
use crate::viewport::TerrainGhost;

/// How far uphill from the click the face is looked for, in units.
const FARTHEST_FACE: f32 = 120.0;
/// Steps of the search, in units.
const FACE_STEP: f32 = 0.5;

/// What the Tunnel Mouth tool is showing, kept between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct MouthView {
    /// The ground under the mouse.
    pub hover: Option<Vec3>,
    /// What the preview was worked out from, and the preview.
    pub key: String,
    pub ghost: Option<TerrainGhost>,
}

impl MouthView {
    /// The preview to draw while `studio`'s Tunnel Mouth tool is held.
    pub(in crate::app) fn shown(&self, studio: &TerrainStudio) -> Option<&TerrainGhost> {
        (studio.tool == Some(TerrainTool::Mouth))
            .then_some(self.ghost.as_ref())
            .flatten()
    }
}

/// Where the mouth for a click at `click` (on the ground) goes, or why it
/// can't: its face is uphill from the click, where the ground first stands
/// high enough over the opening; it faces back down the slope.
pub(super) fn mouth_from(
    tool: &MouthTool,
    click: Vec3,
    data: &TerrainData,
    placement: &Placement,
) -> Result<Mouth, String> {
    let ground = |x: f32, z: f32| placement.ground_y(data, x, z);
    let off = || "Off the terrain: click on the ground".to_owned();
    let floor = ground(click.x, click.z).ok_or_else(off)?;
    // Uphill, from the ground's slope round the click.
    let span = placement.cell_size(data).max_element().max(0.5) * 2.0;
    let slope = |dx: f32, dz: f32| {
        let (a, b) = (
            ground(click.x + dx, click.z + dz),
            ground(click.x - dx, click.z - dz),
        );
        a.zip(b).map(|(a, b)| (a - b) / (2.0 * span)).unwrap_or(0.0)
    };
    let uphill = Vec2::new(slope(span, 0.0), slope(0.0, span));
    if uphill.length() < 0.05 {
        return Err("Flat ground: click at the foot of a slope".to_owned());
    }
    let uphill = uphill.normalize();
    let wanted = floor + tool.height + OPENING_CLEAR as f32 + LEAST_COVER;
    let mut along = FACE_STEP;
    while along <= FARTHEST_FACE {
        let at = Vec2::new(click.x, click.z) + uphill * along;
        let Some(y) = ground(at.x, at.y) else {
            return Err(
                "The hill runs off the terrain before there's room for a tunnel".to_owned(),
            );
        };
        if y >= wanted {
            return Ok(Mouth {
                at: DVec3::new(f64::from(at.x), f64::from(floor), f64::from(at.y)),
                facing: -DVec2::new(f64::from(uphill.x), f64::from(uphill.y)),
                width: f64::from(tool.width),
                height: f64::from(tool.height),
                trim_back: f64::from(along),
            });
        }
        along += FACE_STEP;
    }
    Err(format!(
        "Not enough hill: it never rises {} over here",
        length_label(wanted - floor)
    ))
}

/// The cutting's floor and the opening on its face as one line (world):
/// round the cutting, then up and across the opening.
fn mouth_outline(face: &Mouth) -> Vec<Vec3> {
    let at = face.at.as_vec3();
    let out = Vec3::new(face.facing.x as f32, 0.0, face.facing.y as f32).normalize_or_zero();
    let left = Vec3::new(-out.z, 0.0, out.x);
    let (half, long, high) = (
        face.width as f32 / 2.0 + OPENING_CLEAR as f32,
        face.trim_back as f32,
        face.height as f32,
    );
    let lift = Vec3::Y * 0.08;
    let (face_left, face_right) = (at + left * half + lift, at - left * half + lift);
    vec![
        face_left,
        face_left + out * long,
        face_right + out * long,
        face_right,
        face_right + Vec3::Y * high,
        face_left + Vec3::Y * high,
        face_left,
        face_right,
    ]
}

impl EditorApp {
    /// The mouse over the terrain while the Tunnel Mouth tool is held:
    /// hover updates the preview, a click cuts the mouth.
    pub(super) fn mouth_pointer(&mut self, terrain: InstanceId, pointer: TerrainPointer) {
        self.mouth_view.hover = pointer.point;
        if pointer.pressed
            && let Some(point) = pointer.point
        {
            self.cut_mouth(terrain, point);
        }
        self.refresh_mouth_ghost(terrain);
    }

    /// Cuts the mouth for a click at `click` as one undo step.
    pub(super) fn cut_mouth(&mut self, terrain: InstanceId, click: Vec3) {
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let face = match mouth_from(&self.terrain.mouth, click, data, &placement) {
            Ok(face) => face,
            Err(why) => {
                self.output.warning(format!("No tunnel mouth: {why}."));
                return;
            }
        };
        let planned = mouth::plan(data, &placement, &face, OPENING_CLEAR);
        self.mouth_view.key.clear();
        if !planned.any() {
            return;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.opening_rect);
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        mouth::write(data, &planned);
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
            "Cut Tunnel Mouth".to_owned(),
            TerrainChange::Stroke(edit),
            fields.clone(),
            fields,
        );
        self.output.info(format!(
            "Tunnel mouth: {} wide × {} high, its face {} into the hill, {} dug.",
            length_label(face.width as f32),
            length_label(face.height as f32),
            length_label(face.trim_back as f32),
            volume_label(planned.ground.cut),
        ));
    }

    /// Works the preview out again if what it shows changed.
    fn refresh_mouth_ghost(&mut self, terrain: InstanceId) {
        let Some(hover) = self.mouth_view.hover else {
            self.mouth_view.ghost = None;
            self.mouth_view.key.clear();
            self.terrain.mouth.earth = None;
            return;
        };
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let tool = &self.terrain.mouth;
        let key = format!(
            "{hover:?}{}{}{:?}{}{}",
            tool.width,
            tool.height,
            (placement.position, placement.size),
            data.uid(),
            data.revision()
        );
        if key == self.mouth_view.key {
            return;
        }
        let ghost = mouth_ghost(tool, hover, data, &placement);
        self.mouth_view.key = key;
        self.terrain.mouth.earth = ghost.earth.map(|(dug, _)| dug);
        self.mouth_view.ghost = Some(ghost);
    }
}

/// The preview of the mouth for a click at `click` on `data`.
pub(super) fn mouth_ghost(
    tool: &MouthTool,
    click: Vec3,
    data: &TerrainData,
    placement: &Placement,
) -> TerrainGhost {
    let face = match mouth_from(tool, click, data, placement) {
        Ok(face) => face,
        Err(why) => {
            return TerrainGhost {
                points: vec![click],
                label: why,
                fits: false,
                ..TerrainGhost::default()
            };
        }
    };
    let planned: MouthCut = mouth::plan(data, placement, &face, OPENING_CLEAR);
    let outline = mouth_outline(&face);
    // The cutting's floor alone, closed, for where its sides reach.
    let floor: Vec<Vec3> = outline[..4].iter().copied().chain([outline[0]]).collect();
    let reach = grade::Sides {
        side_slope: mouth::SIDE_RUN,
        ..grade::Sides::default()
    }
    .reach(placement);
    TerrainGhost {
        reach: reach_line(&floor, &planned.ground, reach, data, placement),
        outline,
        points: vec![click, face.at.as_vec3()],
        label: format!(
            "{} wide × {} high · face {} in",
            length_label(face.width as f32),
            length_label(face.height as f32),
            length_label(face.trim_back as f32),
        ),
        fits: true,
        earth: Some((planned.ground.cut, 0.0)),
        convex: false,
    }
}

#[cfg(test)]
#[path = "mouths_tests.rs"]
mod tests;
