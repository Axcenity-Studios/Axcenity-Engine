//! What's by a door outside: a porch light that really shines, a
//! doorbell, the house number and a wall mailbox (`PorchLight`,
//! `Doorbell`, `HouseNumber`, `Mailbox`, all in `FixtureColor`).
//!
//! They go on the outside face of an outside wall, beside the door's
//! casing: the doorbell on the lock side at 1.22 m (48 in), a light the
//! top of which stands just under the door's top, on the lock side or
//! both sides; on the other side a column of the house number (5 in
//! figures, IRC R319's 4 in at least) over the mailbox. A piece that
//! would run off the wall, past its top or into another opening is left
//! out. Each is modeled in centimetres at its real size (a coach lantern
//! 42 cm tall on its wall plate, an up-and-down cylinder 28 cm, a doorbell 8 cm, a mailbox
//! 38 cm wide) and turned onto the wall. The lights shine: a lantern's
//! PointLight inside its glass, a cylinder's two SpotLights up and down
//! the wall ([`door_lights`]).

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Body, Edge, Extrusion, Joins, Sweep};
use glam::{DQuat, DVec2, DVec3};

use super::*;

/// Units in a centimetre.
const CM: f32 = 0.01 / 0.35;
/// Units in a metre.
const M: f32 = 1.0 / 0.35;

/// The warm white of a porch bulb (about 2700 K).
const WARM: Color3 = Color3::new(1.0, 0.78, 0.5);
/// A lit doorbell button's amber ring, and a video doorbell's blue one.
const AMBER: Color3 = Color3::new(0.95, 0.62, 0.28);
const BLUE: Color3 = Color3::new(0.4, 0.68, 1.0);

/// The doorbell's height (its middle) above the floor, metres.
const BELL_UP: f32 = 1.22;
/// The house number's figures: tall, the stroke across, how thick they
/// are and how far they stand off the wall (on hidden pins), cm. Close
/// to it, so a porch light over them throws a thin shadow tucked under
/// each stroke rather than a second number lower down.
const FIGURE: f32 = 12.7;
const STROKE: f32 = 1.6;
const FIGURE_DEPTH: f32 = 0.5;
const FIGURE_OFF: f32 = 0.3;
/// The gap between figures, cm.
const FIGURE_GAP: f32 = 2.4;

/// A door's porch light (`PorchLight`, `PlanPorchLight`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PorchLight {
    #[default]
    None,
    /// A black coach lantern on the lock side.
    Lantern,
    /// Coach lanterns either side.
    Lanterns,
    /// An up-and-down cylinder on the lock side.
    Cylinder,
    /// Cylinders either side.
    Cylinders,
}

impl PorchLight {
    pub const ALL: [PorchLight; 5] = [
        PorchLight::None,
        PorchLight::Lantern,
        PorchLight::Lanterns,
        PorchLight::Cylinder,
        PorchLight::Cylinders,
    ];

    /// Its name, as `PlanPorchLight` has it.
    pub fn name(self) -> &'static str {
        match self {
            PorchLight::None => "None",
            PorchLight::Lantern => "Lantern",
            PorchLight::Lanterns => "Lanterns",
            PorchLight::Cylinder => "Cylinder",
            PorchLight::Cylinders => "Cylinders",
        }
    }

    /// What the Floor Plan panel calls it.
    pub fn label(self) -> &'static str {
        match self {
            PorchLight::None => "None",
            PorchLight::Lantern => "Lantern",
            PorchLight::Lanterns => "Two lanterns",
            PorchLight::Cylinder => "Cylinder",
            PorchLight::Cylinders => "Two cylinders",
        }
    }

    /// Its hover in the Floor Plan panel.
    pub fn tip(self) -> &'static str {
        match self {
            PorchLight::None => "No light by the door.",
            PorchLight::Lantern => "A coach lantern beside the door, on the side it opens from.",
            PorchLight::Lanterns => "A coach lantern either side of the door.",
            PorchLight::Cylinder => {
                "A cylinder washing light up and down the wall beside the door."
            }
            PorchLight::Cylinders => "An up-and-down cylinder either side of the door.",
        }
    }

    fn of(value: Option<&Value>) -> PorchLight {
        match value {
            Some(Value::EnumItem(item)) => PorchLight::ALL
                .into_iter()
                .find(|light| light.name() == item.item)
                .unwrap_or_default(),
            _ => PorchLight::default(),
        }
    }

    fn pair(self) -> bool {
        matches!(self, PorchLight::Lanterns | PorchLight::Cylinders)
    }

    fn lantern(self) -> bool {
        matches!(self, PorchLight::Lantern | PorchLight::Lanterns)
    }

    /// How far its middle is under the door's top, how far it reaches
    /// below its middle, and its width, cm.
    fn size(self) -> (f32, f32, f32) {
        if self.lantern() {
            (28.0, 18.0, 20.0)
        } else {
            (20.0, 14.0, 10.0)
        }
    }
}

/// A door's doorbell (`Doorbell`, `PlanDoorbell`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doorbell {
    #[default]
    None,
    /// A lit push button on a narrow plate.
    Button,
    /// A video doorbell: a camera over its button.
    Video,
}

impl Doorbell {
    pub const ALL: [Doorbell; 3] = [Doorbell::None, Doorbell::Button, Doorbell::Video];

    /// Its name, as `PlanDoorbell` has it.
    pub fn name(self) -> &'static str {
        match self {
            Doorbell::None => "None",
            Doorbell::Button => "Button",
            Doorbell::Video => "Video",
        }
    }

    /// Its hover in the Floor Plan panel.
    pub fn tip(self) -> &'static str {
        match self {
            Doorbell::None => "No doorbell.",
            Doorbell::Button => "A lit push button beside the door's casing.",
            Doorbell::Video => "A video doorbell, its camera over its button.",
        }
    }

    fn of(value: Option<&Value>) -> Doorbell {
        match value {
            Some(Value::EnumItem(item)) => Doorbell::ALL
                .into_iter()
                .find(|bell| bell.name() == item.item)
                .unwrap_or_default(),
            _ => Doorbell::default(),
        }
    }

    /// Its plate's width and height, cm.
    fn size(self) -> (f32, f32) {
        match self {
            Doorbell::Video => (4.6, 13.2),
            _ => (3.3, 8.0),
        }
    }
}

/// What a door has by it outside, as its PlanOpening asks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorDetails {
    pub light: PorchLight,
    pub bell: Doorbell,
    /// The house number, as written: its figures are drawn, anything
    /// else leaves a gap. Empty for none.
    pub number: String,
    pub mailbox: bool,
    /// The lights', number's and mailbox's paint.
    pub color: Color3,
}

impl DoorDetails {
    pub(super) fn of(item: &axcenity_core::Instance) -> DoorDetails {
        let number = match item.property("HouseNumber") {
            Some(Value::String(text)) => text.trim().chars().take(8).collect(),
            _ => String::new(),
        };
        DoorDetails {
            light: PorchLight::of(item.property("PorchLight")),
            bell: Doorbell::of(item.property("Doorbell")),
            number,
            mailbox: flag(item, "Mailbox", false),
            color: color(item, "FixtureColor", Color3::new(0.05, 0.05, 0.05)),
        }
    }

    /// Whether there's nothing to put by the door.
    pub fn is_empty(&self) -> bool {
        self.light == PorchLight::None
            && self.bell == Doorbell::None
            && !self.number.chars().any(|c| c.is_ascii_digit())
            && !self.mailbox
    }
}

/// The wall's outside face beside a door, seen from outside: `x` to the
/// right along it, `out` out of it, `origin` on it level with the door's
/// middle and floor.
#[derive(Clone, Copy, Debug)]
struct Face {
    origin: Vec2,
    x: Vec2,
    out: Vec2,
}

impl Face {
    /// The point `u` units right of the door's middle, `y` up and `z` out
    /// of the face, on the plan.
    fn at(&self, u: f32, y: f32, z: f32) -> Vec3 {
        let p = self.origin + self.x * u + self.out * z;
        Vec3::new(p.x, y, p.y)
    }

    /// The turn taking a box's X along the face (right), its Z out.
    fn turn(&self) -> Quat {
        Quat::from_rotation_y((-self.x.y).atan2(self.x.x))
    }
}

/// Where the pieces go: each one's anchor (units right of the door's
/// middle, units up) and which way it faces, worked out once for the
/// blocks and the lights.
#[derive(Clone, Debug)]
struct Placed {
    face: Face,
    bell: Option<(f32, f32)>,
    lights: Vec<(f32, f32)>,
    number: Option<(f32, f32)>,
    mailbox: Option<(f32, f32)>,
}

/// Where `opening`'s details go, if it's a door in an outside wall with
/// any.
fn placed(plan: &Plan, layout: &Layout, opening: &Opening) -> Option<Placed> {
    let details = &opening.details;
    if opening.kind != OpeningKind::Door || opening.model.is_some() || details.is_empty() {
        return None;
    }
    let hole = plan.hole(opening)?;
    let index = opening.wall.and_then(|id| plan.wall_index(id))?;
    if !super::foundation::is_outside(plan, layout, index) {
        return None;
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    let side = super::openings::inside_side(plan, layout, opening);
    let out = -d.perp() * side;
    let middle = (hole.from + hole.to) / 2.0;
    let reach = wall.thickness / 2.0 + super::cladding::outside_reach(plan, index) + 0.002;
    let face = Face {
        origin: wall.start + d * middle + out * reach,
        x: -d * side,
        out,
    };
    // Along the wall from u (right of the door's middle).
    let along = |u: f32| middle - side * u;
    // Other openings in the same wall (and their casings), to keep clear of.
    let others: Vec<Hole> = plan
        .openings
        .iter()
        .filter(|o| o.id != opening.id && o.wall == opening.wall)
        .filter_map(|o| plan.hole(o))
        .collect();
    let length = wall.length();
    // Whether a piece `width` wide round `u`, from `low` to `high` up,
    // fits on the wall.
    let fits = |u: f32, width: f32, low: f32, high: f32| {
        let (a, b) = (along(u - width / 2.0), along(u + width / 2.0));
        let (a, b) = (a.min(b), a.max(b));
        let ends = wall.thickness.max(0.5);
        a >= ends
            && b <= length - ends
            && low >= 0.0
            && high <= wall.top_at((a + b) / 2.0) - 0.1
            && others.iter().all(|h| {
                b <= h.from - h.trim - 0.1
                    || a >= h.to + h.trim + 0.1
                    || high <= h.sill
                    || low >= h.top + 0.3
            })
    };
    let edge = (hole.to - hole.from) / 2.0 + hole.trim;
    // Seen from outside, a single leaf hung on the right opens from its
    // left: the lock side, where the bell and a lone light go.
    let lock = if opening.leaves == 1 && opening.hinge_right {
        -1.0
    } else {
        1.0
    };
    let floor = hole.sill;
    let mut placed = Placed {
        face,
        bell: None,
        lights: Vec::new(),
        number: None,
        mailbox: None,
    };
    if details.bell != Doorbell::None {
        let (w, h) = details.bell.size();
        let u = lock * (edge + (3.5 + w / 2.0) * CM);
        let y = floor + BELL_UP * M;
        if fits(u, w * CM, y - h / 2.0 * CM, y + h / 2.0 * CM) {
            placed.bell = Some((u, y));
        }
    }
    // The lights: their tops just under the door's top, a lantern's
    // middle at least 1.5 m up.
    let mut light_low = None;
    if details.light != PorchLight::None {
        let (under, below, w) = details.light.size();
        let y = (hole.top - under * CM).max(floor + 1.5 * M);
        let top = y + (under - 3.0) * CM;
        let sides: &[f32] = if details.light.pair() {
            &[1.0, -1.0]
        } else {
            &[1.0]
        };
        for &s in sides {
            let u = lock * s * (edge + (7.0 + w / 2.0) * CM);
            if fits(u, w * CM, y - below * CM, top) {
                placed.lights.push((u, y));
                if s < 0.0 {
                    light_low = Some(y - below * CM);
                }
            }
        }
    }
    // The other side's column: the number over the mailbox, lined up on
    // their left (seen from there, nearest the door).
    let figures = figures_width(&details.number);
    let box_w = 39.0;
    let column = figures.max(if details.mailbox { box_w } else { 0.0 });
    let start = edge + 6.0 * CM;
    let mut ceiling = light_low.map_or(floor + 1.62 * M, |low| low - 8.0 * CM);
    if figures > 0.0 {
        let y = (floor + 1.45 * M).min(ceiling - FIGURE / 2.0 * CM);
        let u = -lock * (start + column / 2.0 * CM);
        let half = FIGURE / 2.0 * CM;
        if fits(u, figures * CM, y - half, y + half) {
            placed.number = Some((u, y));
            ceiling = y - half - 8.0 * CM;
        }
    }
    if details.mailbox {
        // Its lid's top 15.3 cm over its middle, its foot 12 cm under.
        let y = (floor + 1.28 * M).min(ceiling) - 15.3 * CM;
        let u = -lock * (start + column / 2.0 * CM);
        if y - 12.0 * CM > floor + 0.6 * M && fits(u, box_w * CM, y - 13.0 * CM, y + 15.3 * CM) {
            placed.mailbox = Some((u, y));
        }
    }
    Some(placed)
}

/// The pieces by `opening` outside: its porch lights, doorbell, house
/// number and mailbox.
pub(super) fn detail_blocks(plan: &Plan, layout: &Layout, opening: &Opening) -> Vec<Block> {
    let Some(placed) = placed(plan, layout, opening) else {
        return Vec::new();
    };
    let details = &opening.details;
    let paint = part(Material::Plastic, details.color, 0.0);
    let face = placed.face;
    let mut out = Vec::new();
    for &(u, y) in &placed.lights {
        let at = Piece { face, u, y };
        if details.light.lantern() {
            lantern(&at, &paint, &mut out);
        } else {
            cylinder(&at, &paint, &mut out);
        }
    }
    if let Some((u, y)) = placed.bell {
        let at = Piece { face, u, y };
        match details.bell {
            Doorbell::Video => video_doorbell(&at, &paint, &mut out),
            _ => doorbell(&at, &paint, &mut out),
        }
    }
    if let Some((u, y)) = placed.number {
        let at = Piece { face, u, y };
        let metal = part(Material::Metal, details.color, 0.0);
        out.extend(house_number(&at, &details.number, &metal));
    }
    if let Some((u, y)) = placed.mailbox {
        mailbox(&Piece { face, u, y }, &paint, &mut out);
    }
    out
}

/// A light by a door, on the plan: a PointLight shining all round
/// (`toward` None) or a SpotLight shining `toward`, `angle` degrees wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorLight {
    pub at: Vec3,
    pub toward: Option<Vec3>,
    pub angle: f64,
    pub range: f64,
    pub brightness: f64,
    pub lumens: f64,
    /// Its colour temperature, kelvin.
    pub kelvin: f64,
    /// Units round it nothing casts a shadow in (its own fixture), and
    /// its bulb's radius, softening the shadows the rest casts.
    pub shadow_start: f64,
    pub source_radius: f64,
}

/// The lights `opening`'s porch lights shine, warm white (2700 K), with
/// shadows: a bulb inside each lantern's glass, the lantern itself
/// casting none (its frame inside `shadow_start`); or each cylinder's two
/// wide 60° beams up and down the wall from the wall side of its lens,
/// leant 20° into the wall so the brick right by the lamp is lit hardest
/// and the light fades along it. `Brightness` sets them in the default
/// (Artistic) light units, `Lumens` in Physical: 450 lm for a lantern's
/// bulb, and for each beam as much as a 400 lm beam that wide is straight
/// ahead (a spot light's `Lumens` counts as the point light it's cut
/// from: 400 lm over 0.84 sr is about 475 cd, 6,000 lm all round).
pub fn door_lights(plan: &Plan, layout: &Layout, opening: &Opening) -> Vec<DoorLight> {
    let Some(placed) = placed(plan, layout, opening) else {
        return Vec::new();
    };
    let face = placed.face;
    let mut lights = Vec::new();
    for &(u, y) in &placed.lights {
        if opening.details.light.lantern() {
            lights.push(DoorLight {
                at: face.at(u, y + BULB_MIDDLE * CM, LANTERN_OUT * CM),
                toward: None,
                angle: 0.0,
                range: 20.0,
                brightness: 1.0,
                lumens: 450.0,
                kelvin: 2700.0,
                // Past the lantern's cap and pan (their corners 19.5 cm
                // off) and the arm, strut and rod over it (up to 26 cm),
                // so they throw no hard wedges or stripes up and down the
                // wall, but short of the door's reveal and a mailbox under
                // the light, which still shadow it; softened by a bulb 2
                // cm round.
                shadow_start: f64::from(LANTERN_SHADOW_START * CM),
                source_radius: f64::from(2.0 * CM),
            });
        } else {
            // Up or down, leant into the wall.
            let lean = 20f32.to_radians().tan();
            let into = -Vec3::new(face.out.x, 0.0, face.out.y) * lean;
            for (end, way) in [(-14.5, -1.0), (14.5, 1.0)] {
                lights.push(DoorLight {
                    at: face.at(u, y + end * CM, 5.5 * CM),
                    toward: Some((Vec3::Y * way + into).normalize()),
                    angle: 60.0,
                    range: 24.0,
                    brightness: 2.0,
                    lumens: 6_000.0,
                    kelvin: 2700.0,
                    shadow_start: f64::from(1.0 * CM),
                    source_radius: f64::from(3.5 * CM),
                });
            }
        }
    }
    lights
}

/// One piece's anchor on the face: `u` right of the door's middle, `y`
/// up.
struct Piece {
    face: Face,
    u: f32,
    y: f32,
}

impl Piece {
    /// A box `size` cm (across, up, out) round the point `at` cm from the
    /// anchor (right, up, out of the wall).
    fn cube(&self, name: &'static str, at: [f32; 3], size: [f32; 3], look: &Look) -> Block {
        Block {
            name,
            center: self
                .face
                .at(self.u + at[0] * CM, self.y + at[1] * CM, at[2] * CM),
            rotation: self.face.turn(),
            size: Vec3::from_array(size) * CM,
            look: look.clone(),
        }
    }

    /// `body` (modeled in cm round the anchor, turned by `turn` first:
    /// X right, Y up, Z out of the wall) as a solid block.
    fn solid(&self, name: &'static str, mut body: Body, turn: DQuat, look: &Look) -> Option<Block> {
        let Look::Part {
            material,
            color,
            variant,
            ..
        } = look
        else {
            return None;
        };
        let face = self.face.turn().as_dquat() * turn;
        let anchor = self.face.at(self.u, self.y, 0.0);
        let place = |p: &mut [f32; 3]| {
            let local = face * DVec3::from(p.map(f64::from)) * CM as f64;
            *p = (anchor + local.as_vec3()).into();
        };
        body.positions.iter_mut().for_each(place);
        body.pieces.iter_mut().flatten().for_each(place);
        for n in &mut body.normals {
            *n = (face * DVec3::from(n.map(f64::from))).as_vec3().into();
        }
        // Round its box's centre, as a MeshPart's model is.
        let (low, high) = body.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &p| (low.min(p.into()), high.max(p.into())),
        );
        if low.x > high.x {
            return None;
        }
        let center = (low + high) / 2.0;
        let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
        body.positions.iter_mut().for_each(around);
        body.pieces.iter_mut().flatten().for_each(around);
        Some(Block {
            name,
            center,
            rotation: Quat::IDENTITY,
            size: (high - low).max(Vec3::splat(0.01)),
            look: Look::Swept(Arc::new(crate::building::Swept {
                body,
                path: Vec::new(),
                closed: false,
                material: *material,
                color: *color,
                variant: variant.clone(),
                transparency: 0.0,
                wire: None,
                dull: false,
            })),
        })
    }
}

/// Lying a solid modeled rising along Y down flat on the wall: its Y out
/// of the wall, its Z down.
fn flat() -> DQuat {
    DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

/// A rounded rectangle `w` by `h` cm round (0, 0), its corners `r` round.
fn rounded(w: f32, h: f32, r: f32) -> Vec<DVec2> {
    let (w, h) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
    let r = f64::from(r).clamp(0.01, w.min(h) - 0.001);
    let mut points = Vec::new();
    for (cx, cy, from) in [
        (w - r, h - r, 0.0),
        (-w + r, h - r, 90.0),
        (-w + r, -h + r, 180.0),
        (w - r, -h + r, 270.0),
    ] {
        for step in 0..=8 {
            let a = (from + f64::from(step) * 90.0 / 8.0_f64).to_radians();
            points.push(DVec2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    points
}

/// A square `side` cm across round (0, 0), anticlockwise.
fn square(side: f32) -> Vec<DVec2> {
    let h = f64::from(side) / 2.0;
    vec![
        DVec2::new(h, h),
        DVec2::new(-h, h),
        DVec2::new(-h, -h),
        DVec2::new(h, -h),
    ]
}

/// A plate of `outline` lying on the wall, from `z0` to `z1` cm out, its
/// front edge rounded `fillet` cm.
fn plate(outline: Vec<DVec2>, z0: f32, z1: f32, fillet: f32) -> Option<Body> {
    profile::extrude(
        &[outline],
        &Extrusion {
            bottom: f64::from(z0),
            top: f64::from(z1),
            top_edge: if fillet > 0.0 {
                Edge::Fillet(f64::from(fillet))
            } else {
                Edge::Sharp
            },
            ..Extrusion::default()
        },
    )
    .ok()
}

/// A round solid of `section` (radius, height; cm, top first, see
/// [`profile::revolve`]) turned round Y.
fn turned(section: &[(f32, f32)]) -> Option<Body> {
    let section: Vec<DVec2> = section
        .iter()
        .map(|&(r, y)| DVec2::new(f64::from(r), f64::from(y)))
        .collect();
    profile::revolve(&section, 8.0).ok()
}

/// `body` moved `by` cm.
fn moved(mut body: Body, by: [f32; 3]) -> Body {
    let by = Vec3::from_array(by);
    for p in &mut body.positions {
        *p = (Vec3::from(*p) + by).into();
    }
    for p in body.pieces.iter_mut().flatten() {
        *p = (Vec3::from(*p) + by).into();
    }
    body
}

/// `bodies` as one.
fn joined(bodies: impl IntoIterator<Item = Body>) -> Body {
    let mut all = Body::default();
    for body in bodies {
        let base = all.positions.len() as u32;
        all.positions.extend(body.positions);
        all.normals.extend(body.normals);
        all.uvs.extend(body.uvs);
        all.indices
            .extend(body.indices.into_iter().map(|i| i + base));
        all.pieces.extend(body.pieces);
    }
    all
}

/// A black coach lantern hung off the wall: a tall wall plate, an arm
/// out from its top on a diagonal strut, a rod down from the arm's end
/// into the lantern's knob, and a bracket from the plate's foot to the
/// lantern's pan, so it stands 6.5 cm off the wall. The lantern: a square
/// cage of four posts and rails round clear glass, a round clear bulb
/// with glowing filament loops on a dark socket in the pan, a drop
/// finial under the pan and a hipped cap with a knob, 42 cm from the
/// finial to the plate's top. Every piece runs a little into the one it
/// joins.
fn lantern(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    let glass = part(Material::Glass, Color3::new(0.86, 0.88, 0.86), 0.0);
    let bulb_glass = part(Material::Glass, Color3::new(0.95, 0.93, 0.88), 0.0);
    let filament = part(Material::Neon, Color3::new(1.0, 0.6, 0.24), 0.0);
    let brass = part(Material::Metal, Color3::new(0.72, 0.56, 0.3), 0.0);
    // The cage: 16 cm square, 26 cm tall, its back 6.5 cm off the wall.
    let z = LANTERN_OUT;
    let half = 8.0;
    // The wall plate, 38 cm tall from under the pan to over the arm, and
    // what holds the lantern off it. Laid flat its outline's Y is down
    // the wall, so moving it -5 lifts it 5.
    if let Some(plate) = plate(rounded(9.0, 38.0, 1.5), 0.0, 1.6, 0.5) {
        out.extend(at.solid(
            "LanternPlate",
            moved(plate, [0.0, 0.0, -5.0]),
            flat(),
            paint,
        ));
    }
    // The arm, from inside the plate out past the rod.
    let arm_from = 1.2;
    let arm_to = z + 1.6;
    out.push(at.cube(
        "LanternArm",
        [0.0, 21.5, (arm_from + arm_to) / 2.0],
        [1.8, 1.8, arm_to - arm_from],
        paint,
    ));
    // A ball on the arm's end.
    if let Some(ball) = turned(&ball_section(1.15)) {
        out.extend(at.solid(
            "LanternArm",
            moved(ball, [0.0, 21.5, arm_to]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    // The diagonal strut under the arm, from the plate up to it.
    let strut = [DVec3::new(0.0, 15.5, 1.0), DVec3::new(0.0, 21.0, 6.5)];
    if let Some(body) = bar(1.2, &strut) {
        out.extend(at.solid("LanternArm", body, DQuat::IDENTITY, paint));
    }
    // The rod from the arm down into the knob.
    if let Some(rod) = turned(&[(0.0, 21.2), (0.45, 21.2), (0.45, 19.2), (0.0, 19.2)]) {
        out.extend(at.solid(
            "LanternArm",
            moved(rod, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    // The bracket from the plate's foot to the pan's back.
    let back = z - half;
    out.push(at.cube(
        "LanternArm",
        [0.0, -13.6, (1.2 + back + 0.4) / 2.0],
        [1.6, 1.4, back + 0.4 - 1.2],
        paint,
    ));
    for (x, zz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        out.push(at.cube(
            "LanternFrame",
            [x * (half - 0.7), 0.0, z + zz * (half - 0.7)],
            [1.4, 26.0, 1.4],
            paint,
        ));
    }
    for y in [-12.2, 12.2, 4.0] {
        let (thick, tall) = if y == 4.0 { (0.8, 0.9) } else { (1.4, 1.6) };
        for zz in [-1.0, 1.0] {
            out.push(at.cube(
                "LanternFrame",
                [0.0, y, z + zz * (half - thick / 2.0)],
                [2.0 * half - 2.6, tall, thick],
                paint,
            ));
            out.push(at.cube(
                "LanternFrame",
                [zz * (half - thick / 2.0), y, z],
                [thick, tall, 2.0 * half - 2.6],
                paint,
            ));
        }
    }
    // Glass in each side, a little in from the posts' faces.
    for zz in [-1.0, 1.0] {
        out.push(at.cube(
            "LanternGlass",
            [0.0, 0.0, z + zz * (half - 0.7)],
            [2.0 * half - 2.6, 23.2, 0.3],
            &glass,
        ));
        out.push(at.cube(
            "LanternGlass",
            [zz * (half - 0.7), 0.0, z],
            [0.3, 23.2, 2.0 * half - 2.6],
            &glass,
        ));
    }
    // A short dark socket standing in the pan, a brass screw cap and a
    // round clear bulb on it, a cage of four glowing filament loops
    // inside (an "Edison" bulb, as coach lanterns take now).
    if let Some(holder) = turned(&[
        (0.0, -7.6),
        (1.5, -7.6),
        (1.7, -9.0),
        (1.7, -13.0),
        (0.0, -13.0),
    ]) {
        out.extend(at.solid(
            "LanternSocket",
            moved(holder, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    if let Some(cap) = turned(&[(0.0, -5.2), (1.25, -5.2), (1.25, -7.8), (0.0, -7.8)]) {
        out.extend(at.solid(
            "LanternSocket",
            moved(cap, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            &brass,
        ));
    }
    // The glass: a ball 6 cm across over a neck down into the cap.
    let mut glass_section: Vec<(f32, f32)> = (0..=16)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * 0.8 * i as f32 / 16.0;
            (BULB_R * a.cos().max(0.0), BULB_MIDDLE + BULB_R * a.sin())
        })
        .collect();
    glass_section.extend([(1.15, -4.6), (1.15, -5.6), (0.0, -5.6)]);
    if let Some(bulb) = turned(&glass_section) {
        out.extend(at.solid(
            "LanternBulb",
            moved(bulb, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            &bulb_glass,
        ));
    }
    // Four loops from the stem up and out, round the bulb's middle.
    for k in 0..4 {
        let a = std::f64::consts::FRAC_PI_2 * f64::from(k) + 0.4;
        let (x, zz) = (a.cos(), a.sin());
        let wire = [
            DVec3::new(0.15 * x, -3.6, 0.15 * zz),
            DVec3::new(1.15 * x, -1.2, 1.15 * zz),
            DVec3::new(1.15 * x, 1.4, 1.15 * zz),
        ];
        if let Some(body) = bar(0.22, &wire) {
            out.extend(at.solid(
                "LanternFilament",
                moved(body, [0.0, 0.0, z]),
                DQuat::IDENTITY,
                &filament,
            ));
        }
    }
    // The pan under it, a drop finial, the hipped cap and its knob.
    out.push(at.cube("LanternFrame", [0.0, -13.8, z], [18.0, 1.8, 18.0], paint));
    if let Some(drop) = turned(&[
        (0.0, -14.6),
        (1.6, -14.6),
        (1.0, -16.0),
        (0.5, -18.0),
        (0.0, -18.0),
    ]) {
        out.extend(at.solid(
            "LanternFinial",
            moved(drop, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    let cap = profile::extrude(
        &[square(20.0)],
        &Extrusion {
            // The taper is measured from the outline's own plane.
            bottom: 0.0,
            top: 5.5,
            taper: 40.0,
            ..Extrusion::default()
        },
    );
    if let Ok(cap) = cap {
        // Extruded along Y from the XZ plane: (x, y, z) with z the
        // outline's Y.
        out.extend(at.solid(
            "LanternCap",
            moved(cap, [0.0, 12.9, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    if let Some(knob) = turned(&[
        (0.0, 19.9),
        (0.9, 19.7),
        (1.3, 19.0),
        (0.9, 18.2),
        (0.0, 18.2),
    ]) {
        out.extend(at.solid(
            "LanternFinial",
            moved(knob, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
}

/// How far out of the wall a lantern's middle is, cm.
const LANTERN_OUT: f32 = 14.5;
/// Centimetres round a lantern's bulb nothing casts a shadow in.
const LANTERN_SHADOW_START: f32 = 27.0;
/// How far over a lantern's middle its bulb's glass ball's middle is, cm.
const BULB_MIDDLE: f32 = -0.6;
/// A lantern bulb's glass ball's radius, cm.
const BULB_R: f32 = 3.0;

/// A ball `r` cm round, as a section for [`turned`].
fn ball_section(r: f32) -> Vec<(f32, f32)> {
    (0..=12)
        .map(|i| {
            let a = std::f32::consts::PI * (0.5 - i as f32 / 12.0);
            (r * a.cos().max(0.0), r * a.sin())
        })
        .collect()
}

/// A square bar `side` cm across from point to point along `path` (cm,
/// in the piece's own frame).
fn bar(side: f32, path: &[DVec3]) -> Option<Body> {
    let h = f64::from(side) / 2.0;
    let square = [
        DVec2::new(-h, -h),
        DVec2::new(h, -h),
        DVec2::new(h, h),
        DVec2::new(-h, h),
    ];
    let along = (path[path.len() - 1] - path[0]).normalize_or_zero();
    // Any way across the bar will do for its profile's up.
    let up = if along.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    profile::sweep(
        &square,
        path,
        &Sweep {
            up,
            ..Sweep::default()
        },
    )
    .ok()
}

/// An up-and-down wall light: a 10 cm cylinder 28 cm tall on a short arm
/// from a backplate, a frosted lens glowing in each end.
fn cylinder(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    let lens = part(Material::Neon, WARM, 0.0);
    let z = 9.0;
    if let Some(plate) = plate(rounded(7.0, 15.0, 1.0), 0.0, 1.5, 0.5) {
        out.extend(at.solid("WallLightPlate", plate, flat(), paint));
    }
    out.push(at.cube("WallLightArm", [0.0, 0.0, 3.2], [3.4, 5.0, 3.6], paint));
    // Its body, each end's rim standing 0.8 cm past the lens.
    let section = [
        (0.0, 13.2),
        (4.2, 13.2),
        (4.2, 14.0),
        (5.0, 14.0),
        (5.0, -14.0),
        (4.2, -14.0),
        (4.2, -13.2),
        (0.0, -13.2),
    ];
    if let Some(body) = turned(&section) {
        out.extend(at.solid(
            "WallLight",
            moved(body, [0.0, 0.0, z]),
            DQuat::IDENTITY,
            paint,
        ));
    }
    for y in [13.35, -13.35] {
        if let Some(disc) = turned(&[(0.0, 0.15), (4.15, 0.15), (4.15, -0.15), (0.0, -0.15)]) {
            out.extend(at.solid(
                "WallLightLens",
                moved(disc, [0.0, y, z]),
                DQuat::IDENTITY,
                &lens,
            ));
        }
    }
}

/// A lit push button: a narrow plate with rounded corners, an amber ring
/// glowing round a cream button.
fn doorbell(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    let glow = part(Material::Neon, AMBER, 0.0);
    let button = part(Material::SmoothPlastic, Color3::new(0.86, 0.84, 0.78), 0.0);
    let (w, h) = Doorbell::Button.size();
    if let Some(plate) = plate(rounded(w, h, 0.7), 0.0, 1.2, 0.4) {
        out.extend(at.solid("Doorbell", plate, flat(), paint));
    }
    if let Some(ring) = plate(rounded(2.0, 3.1, 0.6), 1.1, 1.35, 0.0) {
        out.extend(at.solid("DoorbellGlow", ring, flat(), &glow));
    }
    if let Some(push) = plate(rounded(1.5, 2.6, 0.5), 1.2, 1.85, 0.25) {
        out.extend(at.solid("DoorbellButton", push, flat(), &button));
    }
}

/// A video doorbell: a long rounded body, a black glass face, a camera
/// lens in a ring at the top and a round button in a lit ring below.
fn video_doorbell(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    let face = part(Material::SmoothPlastic, Color3::new(0.02, 0.02, 0.025), 0.0);
    let lens = part(Material::Glass, Color3::new(0.05, 0.07, 0.1), 0.0);
    let ring = part(Material::Metal, Color3::new(0.55, 0.56, 0.58), 0.0);
    let glow = part(Material::Neon, BLUE, 0.0);
    let (w, h) = Doorbell::Video.size();
    if let Some(body) = plate(rounded(w, h, 2.1), 0.0, 2.4, 0.6) {
        out.extend(at.solid("Doorbell", body, flat(), paint));
    }
    if let Some(front) = plate(rounded(w - 0.7, h - 0.7, 1.8), 2.3, 2.5, 0.0) {
        out.extend(at.solid("DoorbellFace", front, flat(), &face));
    }
    // Round pieces modeled on the wall: discs lying on it.
    let disc = |r: f32, z0: f32, z1: f32| turned(&[(0.0, z1), (r, z1), (r, z0), (0.0, z0)]);
    let lay = flat();
    let on = |body: Body, y: f32| moved(body, [0.0, 0.0, -y]);
    if let Some(b) = disc(1.3, 2.45, 2.6) {
        out.extend(at.solid("DoorbellRing", on(b, 4.2), lay, &ring));
    }
    if let Some(b) = disc(0.85, 2.5, 2.8) {
        out.extend(at.solid("DoorbellLens", on(b, 4.2), lay, &lens));
    }
    if let Some(b) = disc(1.7, 2.45, 2.58) {
        out.extend(at.solid("DoorbellGlow", on(b, -3.6), lay, &glow));
    }
    if let Some(b) = disc(1.35, 2.5, 2.8) {
        out.extend(at.solid("DoorbellButton", on(b, -3.6), lay, &face));
    }
}

/// A horizontal wall mailbox: a box 38 cm wide and 11 deep, 27 cm tall at
/// the wall, its top falling steeply (48°) to 16 cm tall at the front and
/// its bottom rounded at the front; a lid over the whole slope, lipped
/// down over the front, on a hinge along the wall with a knuckle at each
/// end; two newspaper hooks under it.
fn mailbox(at: &Piece, paint: &Look, out: &mut Vec<Block>) {
    // Its side (out, up), extruded across.
    let side = |points: &[(f32, f32)]| -> Vec<DVec2> {
        let mut outline: Vec<DVec2> = points
            .iter()
            .map(|&(z, y)| DVec2::new(f64::from(z), f64::from(y)))
            .collect();
        // Anticlockwise, as an extrusion's outline goes.
        if profile::signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        outline
    };
    let across = |outline: Vec<DVec2>, w: f32, round: f64| {
        profile::extrude(
            &[outline],
            &Extrusion {
                bottom: -f64::from(w) / 2.0,
                top: f64::from(w) / 2.0,
                bottom_edge: Edge::Fillet(round),
                top_edge: Edge::Fillet(round),
                ..Extrusion::default()
            },
        )
        .ok()
    };
    // The outline's X out of the wall and Y up, extruded along X: the
    // solid's (x, y, z) is (out, along, up), turned to (along, up, out).
    let turn = DQuat::from_mat3(&glam::DMat3::from_cols(DVec3::Z, DVec3::X, DVec3::Y));
    // The body, its front-bottom edge rounded 3 cm.
    let mut outline = vec![(0.0, -12.0)];
    for step in 0..=6 {
        let a = (-90.0 + 15.0 * step as f32).to_radians();
        outline.push((7.0 + 3.0 * a.cos(), -9.0 + 3.0 * a.sin()));
    }
    outline.extend([(10.0, 3.7), (0.0, 14.7)]);
    if let Some(b) = across(side(&outline), 38.0, 0.5) {
        out.extend(at.solid("Mailbox", b, turn, paint));
    }
    // The lid: 0.6 cm thick, 0.3 over the body's slope, past the front by
    // 1.2 cm and down 2.4 there.
    let fall = 1.1;
    let lid = side(&[
        (0.0, 15.6),
        (11.2, 15.6 - fall * 11.2),
        (11.2, 0.9),
        (10.6, 0.9),
        (10.6, 15.0 - fall * 10.6),
        (0.0, 15.0),
    ]);
    if let Some(b) = across(lid, 39.0, 0.15) {
        out.extend(at.solid("MailboxLid", b, turn, paint));
    }
    // The hinge along the wall: a rolled edge between two knuckles, a pin
    // through each knuckle's end.
    let along = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let roll =
        |r: f32, w: f32| turned(&[(0.0, w / 2.0), (r, w / 2.0), (r, -w / 2.0), (0.0, -w / 2.0)]);
    if let Some(rod) = roll(0.6, 34.6) {
        out.extend(at.solid("MailboxLid", moved(rod, [15.4, 0.0, 0.85]), along, paint));
    }
    for x in [-1.0f32, 1.0] {
        if let Some(knuckle) = roll(0.85, 2.2) {
            // Turned onto X afterwards: (x, y) becomes (-y, x).
            let at_end = moved(knuckle, [15.4, -x * 18.4, 0.85]);
            out.extend(at.solid("MailboxLid", at_end, along, paint));
        }
        if let Some(pin) = roll(0.35, 0.6) {
            let at_end = moved(pin, [15.4, -x * 19.7, 0.85]);
            out.extend(at.solid("MailboxLid", at_end, along, paint));
        }
    }
    for x in [-12.0, 12.0] {
        out.push(at.cube("Mailbox", [x, -12.8, 3.5], [1.0, 1.2, 7.0], paint));
        out.push(at.cube("Mailbox", [x, -11.6, 6.6], [1.0, 3.6, 0.9], paint));
    }
}

/// How wide `number`'s figures are, cm: 0 with none.
fn figures_width(number: &str) -> f32 {
    let mut width = 0.0;
    let mut any = false;
    for c in number.chars() {
        if c.is_ascii_digit() {
            any = true;
        }
        width += advance(c);
    }
    if any { width - FIGURE_GAP } else { 0.0 }
}

/// How far a figure (or a gap) moves the next one along, cm.
fn advance(c: char) -> f32 {
    match c {
        '1' => FIGURE * 0.42 + FIGURE_GAP,
        c if c.is_ascii_digit() => FIGURE * 0.6 + FIGURE_GAP,
        _ => FIGURE * 0.35,
    }
}

/// The strokes of figure `c` on a box 0.6 wide (0.42 for a 1) and 1
/// tall: lines through their points, and whether each closes.
fn strokes(c: char) -> Vec<(Vec<Vec2>, bool)> {
    let arc = |center: Vec2, r: Vec2, from: f32, to: f32| -> Vec<Vec2> {
        let steps = (((to - from).abs() / 7.5).ceil() as usize).max(2);
        (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                center + Vec2::new(a.cos() * r.x, a.sin() * r.y)
            })
            .collect()
    };
    let ring = |center: Vec2, r: Vec2| {
        let mut points = arc(center, r, 90.0, 90.0 + 360.0);
        points.pop();
        (points, true)
    };
    let line = |points: &[(f32, f32)]| -> Vec<Vec2> {
        points.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
    };
    let six = || {
        // The stem curving down from the top right into the loop.
        let stem: Vec<Vec2> = (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let (a, b, c) = (
                    Vec2::new(0.47, 1.0),
                    Vec2::new(0.07, 0.86),
                    Vec2::new(0.035, 0.3),
                );
                a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + c * t * t
            })
            .collect();
        vec![
            (stem, false),
            ring(Vec2::new(0.3, 0.29), Vec2::new(0.265, 0.27)),
        ]
    };
    match c {
        '0' => vec![ring(Vec2::new(0.3, 0.5), Vec2::new(0.27, 0.47))],
        // Strokes meeting at a sharp corner are separate, so neither's
        // mitre spikes out past the figure.
        '1' => vec![
            (line(&[(0.27, 1.0), (0.27, 0.0)]), false),
            (line(&[(0.04, 0.8), (0.27, 0.98)]), false),
        ],
        '2' => {
            let mut top = arc(Vec2::new(0.3, 0.73), Vec2::new(0.26, 0.25), 165.0, -35.0);
            top.push(Vec2::new(0.03, 0.0));
            vec![(top, false), (line(&[(0.0, 0.0), (0.6, 0.0)]), false)]
        }
        '3' => vec![
            (
                arc(Vec2::new(0.29, 0.755), Vec2::new(0.235, 0.23), 155.0, -90.0),
                false,
            ),
            (
                arc(Vec2::new(0.29, 0.27), Vec2::new(0.28, 0.255), 90.0, -155.0),
                false,
            ),
        ],
        '4' => vec![
            (line(&[(0.44, 0.0), (0.44, 1.0)]), false),
            (line(&[(0.44, 1.0), (0.02, 0.3)]), false),
            (line(&[(0.0, 0.3), (0.6, 0.3)]), false),
        ],
        '5' => {
            let mut s = line(&[(0.56, 1.0), (0.1, 1.0), (0.07, 0.56)]);
            let center = Vec2::new(0.3, 0.315);
            let r = Vec2::new(0.285, 0.3);
            let mut tail = arc(center, r, 125.0, -150.0);
            tail.remove(0);
            s.extend(tail);
            vec![(s, false)]
        }
        '6' => six(),
        '9' => six()
            .into_iter()
            .map(|(points, closed)| {
                (
                    points
                        .into_iter()
                        .map(|p| Vec2::new(0.6 - p.x, 1.0 - p.y))
                        .collect(),
                    closed,
                )
            })
            .collect(),
        '7' => vec![
            (line(&[(0.0, 1.0), (0.6, 1.0)]), false),
            (line(&[(0.58, 1.0), (0.2, 0.0)]), false),
        ],
        '8' => vec![
            ring(Vec2::new(0.3, 0.765), Vec2::new(0.22, 0.22)),
            ring(Vec2::new(0.3, 0.275), Vec2::new(0.27, 0.26)),
        ],
        _ => Vec::new(),
    }
}

/// The house number's figures, cut from flat metal 1.6 cm across the
/// stroke and standing 3 mm off the wall, as one solid named
/// HouseNumber centred on the anchor.
fn house_number(at: &Piece, number: &str, look: &Look) -> Option<Block> {
    let width = figures_width(number);
    let mut x = -width / 2.0;
    let mut bodies = Vec::new();
    let half = f64::from(STROKE) / 2.0;
    let profile = [
        DVec2::new(-half, f64::from(FIGURE_OFF)),
        DVec2::new(half, f64::from(FIGURE_OFF)),
        DVec2::new(half, f64::from(FIGURE_OFF + FIGURE_DEPTH)),
        DVec2::new(-half, f64::from(FIGURE_OFF + FIGURE_DEPTH)),
    ];
    let how = Sweep {
        up: DVec3::Z,
        joins: Joins::Mitre,
        ..Sweep::default()
    };
    // Strokes drawn on the stroke's middle: shrink the box by half a
    // stroke so the figure's outside is FIGURE tall.
    let inner = FIGURE - STROKE;
    for c in number.chars() {
        for (points, closed) in strokes(c) {
            let path: Vec<DVec3> = points
                .iter()
                .map(|p| {
                    DVec3::new(
                        f64::from(x + STROKE / 2.0 + p.x * inner),
                        f64::from(-inner / 2.0 + p.y * inner),
                        0.0,
                    )
                })
                .collect();
            let how = Sweep { closed, ..how };
            if let Ok(body) = profile::sweep(&profile, &path, &how) {
                bodies.push(body);
            }
        }
        x += advance(c);
    }
    if bodies.is_empty() {
        return None;
    }
    at.solid("HouseNumber", joined(bodies), DQuat::IDENTITY, look)
}
