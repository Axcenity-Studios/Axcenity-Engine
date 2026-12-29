//! The Tunnel Mouth tool in the viewport (`terrain::mouth`): click at the
//! foot of a slope where a tunnel starts. The mouth's face goes into the
//! hill, uphill from the click, to where there's room over the opening
//! for it ([`axcenity_terrain::mouth::LEAST_COVER`]), and a level cutting
//! runs from the click to it. Before the click a blue outline shows the
//! cutting and the opening at its face, a dashed line where the cutting's
//! sides meet the land, and its size by the cursor; red with the reason
//! when there's no hill to go into. One undo step each; the tool stays
//! armed.

use axcenity_core::{ClassName, Color3, Material, PartType, Value, Vector3};
use axcenity_render::glam::{DVec2, DVec3};
use axcenity_terrain::grade;
use axcenity_terrain::mouth::{self, LEAST_COVER, Mouth, MouthCut, OPENING_CLEAR, SIDE_RUN};

use super::grading::{length_label, reach_line, volume_label};
use super::*;
use crate::terrain_studio::{MouthTool, TerrainStudio};
use crate::viewport::TerrainGhost;

/// How far the lined bore runs into the hill behind the face, in units.
pub(super) const BORE_DEPTH: f64 = 16.0;
/// A tunnel lining's and its roof's thickness, as a road tunnel's
/// (`procedural` `structures/tunnels.rs`).
const LINING: f64 = 1.4;
const ROOF: f64 = 2.0;
/// How far the floor slab and the walls go down under the opening's floor.
const FLOOR_BURY: f64 = 1.4;
/// How far the portal stands out of the face.
const PORTAL_OUT: f64 = 0.6;
/// How far over the opening's top (with its clearance) the hill behind
/// the face comes down to, for the portal's top: the lining's roof and a
/// little ground over it.
const HEADWALL: f64 = ROOF;

/// How far a wing wall's tip goes down into the ground at its end.
const TIP_SINK: f64 = 0.5;
/// A road tunnel's lining and portal concrete, and the dark far end.
const LINING_CONCRETE: [f32; 3] = [0.72, 0.71, 0.68];
const PORTAL_CONCRETE: [f32; 3] = [0.64, 0.63, 0.6];
const BORE_DARK: [f32; 3] = [0.05, 0.05, 0.05];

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
                headwall: HEADWALL,
                rounding: grade::ROUNDING,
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
        // The hole and the bore lining it, one undo step.
        let before = self.world.clone();
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        mouth::write(data, &planned);
        // Fitted to the ground as cut.
        let pieces = bore_pieces(&face, &planned, data, &placement);
        let workspace = self.world.workspace();
        let Ok(model) = self.world.create(ClassName::Model) else {
            return;
        };
        let _ = self.world.set_name(model, mouth::MOUTH_MODEL);
        let _ = self.world.set_parent(model, Some(workspace));
        for piece in pieces {
            piece.insert(&mut self.world, model);
        }
        self.history
            .record_world(&mut self.world, "Cut Tunnel Mouth".to_owned(), before);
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

/// A box of the bore's lining: its middle and size (world, in the
/// bore's own turn), what it's made of.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BorePiece {
    pub name: &'static str,
    pub middle: DVec3,
    pub size: DVec3,
    /// Degrees about Y: the box's Z runs along the bore.
    pub turn: f64,
    /// A wedge (a wing wall) or a block; a wedge is turned upside down
    /// (180° about its Z), so its slope is underneath.
    pub shape: PartType,
    pub material: Material,
    pub color: [f32; 3],
}

impl BorePiece {
    fn insert(&self, world: &mut World, model: InstanceId) {
        let Ok(part) = world.create(ClassName::Part) else {
            return;
        };
        let v = |v: DVec3| Value::Vector3(Vector3::new(v.x as f32, v.y as f32, v.z as f32));
        let _ = world.set_name(part, self.name);
        for (name, value) in [
            ("Size", v(self.size)),
            ("Position", v(self.middle)),
            ("Shape", Value::PartType(self.shape)),
            ("Orientation", v(DVec3::new(0.0, self.turn, 0.0))),
            ("Anchored", Value::Bool(true)),
            ("Material", Value::Material(self.material)),
            (
                "Color",
                Value::Color3(Color3::new(self.color[0], self.color[1], self.color[2])),
            ),
        ] {
            let _ = world.set_property(part, name, value);
        }
        let _ = world.set_parent(part, Some(model));
    }
}

/// The lined bore behind `face`'s opening (`data` as cut): its walls,
/// roof and floor running [`BORE_DEPTH`] into the hill, a dark end where
/// it goes on, and a portal round the opening that fills the cells holed
/// at the face up to the ground over them (a heightfield can't stand over
/// an opening, so the hole runs up through the hill there), with a wing
/// wall each side over the step between the cutting's side slope and the
/// ground behind the face, out to where they meet. A road or railway tunnel that
/// meets this mouth later brings its own lining and portal in place of
/// these.
pub(super) fn bore_pieces(
    face: &Mouth,
    cut: &MouthCut,
    data: &TerrainData,
    placement: &Placement,
) -> Vec<BorePiece> {
    let out = face.facing.normalize_or_zero();
    if out == DVec2::ZERO || cut.holed.is_empty() {
        return Vec::new();
    }
    let side = out.perp();
    let (half, high) = (face.width / 2.0, face.height);
    let floor = face.at.y;
    let base = DVec2::new(face.at.x, face.at.z);
    // How far the holed cells reach across and out from the face, and the
    // highest ground over them.
    let cell = placement.cell_size(data).max_element() as f64;
    let (mut across, mut outward, mut top) = (half, cell, floor + high + ROOF);
    for &(cx, cz) in &cut.holed {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, z) = (cx + dx, cz + dz);
            let corner = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let from = DVec2::new(corner.x as f64, corner.y as f64) - base;
            across = across.max(from.dot(side).abs());
            outward = outward.max(from.dot(out));
            let y = placement.world_y(data.height(x as isize, z as isize)) as f64;
            top = top.max(y);
        }
    }
    let turn = out.x.atan2(out.y).to_degrees();
    // A box `a0`..`a1` along `out` (negative into the hill), `s0`..`s1`
    // across and `y0`..`y1` up.
    let piece = |name,
                 (a0, a1): (f64, f64),
                 (s0, s1): (f64, f64),
                 (y0, y1): (f64, f64),
                 material,
                 color| {
        let middle = base + out * ((a0 + a1) / 2.0) + side * ((s0 + s1) / 2.0);
        BorePiece {
            name,
            middle: DVec3::new(middle.x, (y0 + y1) / 2.0, middle.y),
            size: DVec3::new(s1 - s0, y1 - y0, a1 - a0),
            turn,
            shape: PartType::Block,
            material,
            color,
        }
    };
    let run = (-BORE_DEPTH, outward);
    let wall = half + LINING;
    let bottom = floor - FLOOR_BURY;
    let roof = floor + high;
    let lining = |name, s, y| piece(name, run, s, y, Material::Concrete, LINING_CONCRETE);
    let portal_out = (-outward.max(cell), outward + PORTAL_OUT);
    let portal = |name, s, y| piece(name, portal_out, s, y, Material::Concrete, PORTAL_CONCRETE);
    let mut pieces = vec![
        lining("TunnelLining", (-wall, -half), (bottom, roof + ROOF)),
        lining("TunnelLining", (half, wall), (bottom, roof + ROOF)),
        lining("TunnelLining", (-wall, wall), (roof, roof + ROOF)),
        // Its top a little over the cutting's floor, so the two don't
        // flicker where they meet.
        lining(mouth::MOUTH_FLOOR, (-half, half), (bottom, floor + 0.03)),
        piece(
            mouth::MOUTH_END,
            (-BORE_DEPTH - 0.5, -BORE_DEPTH),
            (-wall, wall),
            (bottom, roof + ROOF),
            Material::SmoothPlastic,
            BORE_DARK,
        ),
    ];
    // The portal: over the opening up to the ground, and beside it as far
    // as the hole goes.
    let reach = across + 0.3;
    let crown = top + 0.3;
    pieces.push(portal("TunnelPortal", (-reach, reach), (roof, crown)));
    if reach > half {
        pieces.push(portal("TunnelPortal", (-reach, -half), (bottom, roof)));
        pieces.push(portal("TunnelPortal", (half, reach), (bottom, roof)));
    }
    // The wings: from the portal's side out to where the cutting's side,
    // rising at 1 in SIDE_RUN from the cut's edge, meets the ground just
    // behind the portal (at most the portal's top). Each is a block from
    // the cutting's side up to the ground there under a wedge sloping from
    // the portal's top down to it, so a wing closes the step between the
    // cutting and the ground behind the face but never stands over the
    // land beside the cutting (a mouth on a ridge, its ground falling away
    // to the sides).
    let cut_edge = half + OPENING_CLEAR;
    let run = f64::from(SIDE_RUN);
    let slope_at = |s: f64| floor + (s - cut_edge).max(0.0) / run;
    let wing_end = cut_edge + run * (crown - floor);
    let foot = slope_at(reach).min(crown - 0.1);
    let along = (portal_out.0 + portal_out.1) / 2.0;
    let thick = portal_out.1 - portal_out.0;
    for way in [1.0, -1.0] {
        let land = |s: f64| {
            let at = base + out * (portal_out.0 - 0.5) + side * (way * s);
            placement
                .ground_y(data, at.x as f32, at.y as f32)
                .map(f64::from)
        };
        let mut end = reach;
        while end < wing_end {
            end = (end + 0.25).min(wing_end);
            if land(end).is_none_or(|land| land <= slope_at(end) + 0.05) {
                break;
            }
        }
        if end <= reach + 0.1 {
            continue;
        }
        // Its tip comes down into the ground, the lowest of the cutting's
        // side there as planned, as cut (rounded) in front of the wing and
        // behind it, by TIP_SINK, so it neither hangs over the ground nor
        // stands out of the slope.
        let front = |s: f64| {
            let at = base + out * (portal_out.1 + 0.3) + side * (way * s);
            placement
                .ground_y(data, at.x as f32, at.y as f32)
                .map(f64::from)
        };
        let ground = [land(end), front(end)]
            .into_iter()
            .flatten()
            .fold(slope_at(end), f64::min);
        let level = (ground - TIP_SINK).max(foot).min(crown - 0.05);
        let middle = base + out * along + side * (way * (reach + end) / 2.0);
        // Its +Z points in, toward the opening: a wedge is high at +Z.
        let inward = side * -way;
        let wing = |y0: f64, y1: f64, shape| BorePiece {
            name: "TunnelWing",
            middle: DVec3::new(middle.x, (y0 + y1) / 2.0, middle.y),
            size: DVec3::new(thick, y1 - y0, end - reach),
            turn: inward.x.atan2(inward.y).to_degrees(),
            shape,
            material: Material::Concrete,
            color: PORTAL_CONCRETE,
        };
        if level > foot + 0.05 {
            pieces.push(wing(foot, level, PartType::Block));
        }
        pieces.push(wing(level, crown, PartType::Wedge));
    }
    pieces
}

#[cfg(test)]
#[path = "mouths_tests.rs"]
mod tests;
