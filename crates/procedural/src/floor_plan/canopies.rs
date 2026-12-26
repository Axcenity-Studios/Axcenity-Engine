//! Awnings and door canopies over a PlanOpening, outside (the building
//! gap list, 2026-12-25): a fabric awning, plain or striped, with open or
//! closed sides; a standing-seam metal canopy on tie rods; a bracketed
//! door hood; and a flat canopy hung on chains. Every piece is swept from
//! a profile (`sweeps::swept`), so nothing needs a model file.
//!
//! Each is as wide as the opening and its trim, with `SPREAD` more each
//! side, its back against the outside of the wall (over any cladding and
//! its relief, `cladding::outside_reach`), its top `ABOVE_WINDOW` or
//! `ABOVE_DOOR` over the opening's top (clear of its frame or casing),
//! and as deep as `CanopyDepth` (0 takes the style's own).
//!
//! The profiles are drawn as the sweep takes them (`mesh_edit` `profile`
//! `sweep`): X out of the wall, Y up, from the canopy's back top edge.

use axcenity_mesh_edit::profile::{Body, Joins, Sweep};
use glam::DVec2;

use super::*;

/// Units the canopy reaches past each side of the opening; a door hood
/// or a fabric awning further, so its brackets or arms stand clear of the
/// casing.
const SPREAD: f32 = 0.35;
const BRACED_SPREAD: f32 = 0.6;
/// Units its top is over a window's top (clear of the frame's head).
const ABOVE_WINDOW: f32 = 0.35;
/// Units its top is over a door's top (clear of the casing over it).
const ABOVE_DOOR: f32 = 0.55;
/// Units it keeps under its wall's top.
const UNDER_WALL_TOP: f32 = 0.1;
/// A fabric awning's cloth: thickness, how far it falls for each unit
/// out, and each stripe's width.
const CLOTH: f32 = 0.025;
const CLOTH_FALL: f32 = 0.6;
const STRIPE: f32 = 0.6;
/// Its frame: the steel tube's radius (an inch across), the most room
/// between two rafters, and how far down the wall its arms' feet are for
/// each unit it's deep, under the cloth's front.
const TUBE: f32 = 0.035;
const RAFTER_SPACING: f32 = 2.4;
const ARM_DROP: f32 = 0.3;
/// How far the cloth sags between two rafters, for each unit between
/// them, at the middle of the slope.
/// (About 5 cm across an 84 cm bay: enough to read as slack canvas in
/// soft light, not stretched card.)
const SAG: f32 = 0.055;
/// Its valance: how far it hangs (to a scallop's tips), a scallop's depth
/// and its width as near as fits; the hem's height and thickness; the
/// welt along its top's radius.
const VALANCE: f32 = 0.55;
const SCALLOP: (f32, f32) = (0.2, 0.6);
const HEM: (f32, f32) = (0.07, 0.06);
/// How far the hem reaches past the valance's foot and ends.
const HEM_PAST: f32 = 0.008;
const WELT: f32 = 0.022;
/// Cuts down the slope, round the front bar and along the width between
/// two rafters.
const SLOPE_STEPS: usize = 12;
const ROLL_STEPS: usize = 6;
const BAY_STEPS: usize = 10;

/// The material file a fabric awning's cloth is drawn in: woven canvas
/// (`assets/finishes/awning_canvas_*`), which its colour dyes and which
/// lets a little light through. The editor writes it into the project.
pub const AWNING_CANVAS: &str = "assets/materials/finishes/Awning canvas.material.json";
/// A metal canopy's sheet: thickness, fall for each unit out, its
/// standing seams' spacing, width and height, its front lip's height.
const SHEET: f32 = 0.04;
const SHEET_FALL: f32 = 0.35;
const SEAM_SPACING: f32 = 1.2;
const SEAM: (f32, f32) = (0.035, 0.07);
const LIP: f32 = 0.32;
/// How far over the canopy's back a tie rod or chain is fixed to the
/// wall, and in from each end.
const HANGER_RISE: f32 = 1.6;
const HANGER_IN: f32 = 0.2;
/// A tie rod's radius, and a wall plate's size (square, thickness).
const ROD: f64 = 0.025;
const PLATE: (f32, f32) = (0.22, 0.03);
/// A door hood's soffit under its back top edge, its fall for each unit
/// out, and its brackets' thickness and depth (down the wall) for each
/// unit the hood is deep.
const HOOD_SOFFIT: f32 = 0.4;
const HOOD_FALL: f32 = 0.3;
const BRACKET_THICK: f32 = 0.28;
const BRACKET_DROP: f32 = 0.9;
/// A flat canopy's slab thickness.
const SLAB: f32 = 0.22;
/// Under a metal or flat canopy: soffit panels' thickness and the joint
/// left open between two, and the edge lip's thickness and how far it
/// turns down under the canopy.
const SOFFIT: f32 = 0.015;
const JOINT: f32 = 0.03;
const EDGE: f32 = 0.03;
const EDGE_LIP: f32 = 0.1;
/// A chain's links: length, width and wire radius.
const LINK: (f32, f32) = (0.16, 0.09);
const WIRE: f64 = 0.018;
/// Cuts round each of a link's two ends.
const LINK_STEPS: usize = 6;

/// What hangs over an opening outside (`Canopy`, `PlanCanopy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CanopyStyle {
    #[default]
    None,
    /// Sloping cloth on a pipe frame, a valance along its front.
    Fabric,
    /// The same in stripes of `CanopyColor` and `CanopyStripeColor`.
    Striped,
    /// A standing-seam metal sheet held up by two tie rods.
    Metal,
    /// A painted wooden hood over a door on two curved brackets.
    Hood,
    /// A flat metal canopy hung from the wall on two chains.
    Chains,
}

impl CanopyStyle {
    pub const ALL: [CanopyStyle; 6] = [
        CanopyStyle::None,
        CanopyStyle::Fabric,
        CanopyStyle::Striped,
        CanopyStyle::Metal,
        CanopyStyle::Hood,
        CanopyStyle::Chains,
    ];

    /// Its name, as `PlanCanopy` has it.
    pub fn name(self) -> &'static str {
        match self {
            CanopyStyle::None => "None",
            CanopyStyle::Fabric => "Fabric",
            CanopyStyle::Striped => "Striped",
            CanopyStyle::Metal => "Metal",
            CanopyStyle::Hood => "Hood",
            CanopyStyle::Chains => "Chains",
        }
    }

    /// What the Floor Plan panel calls it.
    pub fn label(self) -> &'static str {
        match self {
            CanopyStyle::None => "None",
            CanopyStyle::Fabric => "Awning",
            CanopyStyle::Striped => "Striped",
            CanopyStyle::Metal => "Metal",
            CanopyStyle::Hood => "Door hood",
            CanopyStyle::Chains => "On chains",
        }
    }

    /// Its hover in the Floor Plan panel.
    pub fn tip(self) -> &'static str {
        match self {
            CanopyStyle::None => "Nothing over it outside.",
            CanopyStyle::Fabric => {
                "A canvas awning on a thin steel frame, with a valance along its front."
            }
            CanopyStyle::Striped => "The canvas awning in stripes of its two colors.",
            CanopyStyle::Metal => "A standing-seam metal canopy held up by two tie rods.",
            CanopyStyle::Hood => "A painted wooden hood on two curved brackets.",
            CanopyStyle::Chains => "A flat metal canopy hung from the wall on two chains.",
        }
    }

    /// Whether it's a canvas awning, with a valance and sides.
    pub fn is_fabric(self) -> bool {
        matches!(self, CanopyStyle::Fabric | CanopyStyle::Striped)
    }

    pub(super) fn of(value: Option<&Value>) -> CanopyStyle {
        match value {
            Some(Value::EnumItem(item)) => CanopyStyle::ALL
                .into_iter()
                .find(|style| style.name() == item.item)
                .unwrap_or_default(),
            _ => CanopyStyle::default(),
        }
    }

    /// Units deep it is when `CanopyDepth` is 0: over a door or a window.
    fn depth(self, door: bool) -> f32 {
        match (self, door) {
            (CanopyStyle::Fabric | CanopyStyle::Striped, false) => 2.2,
            (CanopyStyle::Fabric | CanopyStyle::Striped, true) => 2.8,
            (CanopyStyle::Metal, _) => 2.6,
            (CanopyStyle::Hood, _) => 2.0,
            (CanopyStyle::Chains, _) => 3.0,
            (CanopyStyle::None, _) => 0.0,
        }
    }
}

/// How a fabric awning's valance ends (`CanopyValance`, `PlanValance`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Valance {
    /// Cut in round scallops, a hem following them.
    #[default]
    Scalloped,
    /// Cut straight, hemmed.
    Straight,
}

impl Valance {
    pub const ALL: [Valance; 2] = [Valance::Scalloped, Valance::Straight];

    /// Its name, as `PlanValance` has it.
    pub fn name(self) -> &'static str {
        match self {
            Valance::Scalloped => "Scalloped",
            Valance::Straight => "Straight",
        }
    }

    /// Its hover in the Floor Plan panel.
    pub fn tip(self) -> &'static str {
        match self {
            Valance::Scalloped => "The valance cut in round scallops, hemmed along them.",
            Valance::Straight => "The valance cut straight, with a hem.",
        }
    }

    fn of(value: Option<&Value>) -> Valance {
        match value {
            Some(Value::EnumItem(item)) => Valance::ALL
                .into_iter()
                .find(|valance| valance.name() == item.item)
                .unwrap_or_default(),
            _ => Valance::default(),
        }
    }
}

/// An opening's canopy as its PlanOpening asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Canopy {
    pub style: CanopyStyle,
    /// Units out from the wall; 0 for the style's own.
    pub depth: f32,
    /// A fabric awning's ends are closed with cloth.
    pub sides: bool,
    /// How a fabric awning's valance ends.
    pub valance: Valance,
    pub color: Color3,
    pub stripe_color: Color3,
}

impl Canopy {
    pub(super) fn of(item: &axcenity_core::Instance) -> Canopy {
        Canopy {
            style: CanopyStyle::of(item.property("Canopy")),
            depth: number(item, "CanopyDepth", 0.0).clamp(0.0, 20.0),
            sides: flag(item, "CanopySides", false),
            valance: Valance::of(item.property("CanopyValance")),
            color: color(item, "CanopyColor", Color3::new(0.12, 0.3, 0.22)),
            stripe_color: color(item, "CanopyStripeColor", Color3::new(0.93, 0.9, 0.82)),
        }
    }
}

/// Where a canopy goes: along its wall's outside face, from `a` to `b`
/// (on the plan, walking so the wall is on the left and out on the right,
/// as the profiles are drawn), its back top edge `top` units up.
struct Seat {
    a: Vec2,
    b: Vec2,
    top: f32,
    /// Out of the wall, on the plan.
    out: Vec2,
    /// Units from `top` up to the wall's top: how high a tie rod or chain
    /// can be fixed.
    room: f32,
    /// Units from `top` down to the lowest an awning's arm may be fixed
    /// (over a window's sill, or the floor under a door): negative.
    low: f32,
}

impl Seat {
    /// The point `along` (0 at `a`, 1 at `b`), `x` out and `y` up from the
    /// back top edge.
    fn at(&self, along: f32, x: f32, y: f32) -> Vec3 {
        let p = self.a.lerp(self.b, along) + self.out * x;
        Vec3::new(p.x, self.top + y, p.y)
    }

    /// Units along `a` to `b` as a share of the way.
    fn share(&self, units: f32) -> f32 {
        units / self.a.distance(self.b).max(1e-4)
    }

    /// `outline` swept along the seat from `from` to `to` (shares).
    fn along(
        &self,
        name: &'static str,
        outline: &[DVec2],
        (from, to): (f32, f32),
        look: &Look,
    ) -> Option<Block> {
        let path = [self.at(from, 0.0, 0.0), self.at(to, 0.0, 0.0)];
        sweeps::swept(name, outline, &path, &sweeps::open(), look)
    }
}

/// A rectangle's outline from `(x0, y0)` to `(x1, y1)`, anticlockwise.
fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<DVec2> {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .into_iter()
        .map(|(x, y)| DVec2::new(f64::from(x), f64::from(y)))
        .collect()
}

/// A polygon's outline from points.
fn poly(points: &[(f32, f32)]) -> Vec<DVec2> {
    points
        .iter()
        .map(|&(x, y)| DVec2::new(f64::from(x), f64::from(y)))
        .collect()
}

/// A round bar's profile, `r` across its middle.
fn round(r: f64) -> Vec<DVec2> {
    (0..12)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            DVec2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

/// A straight round bar from `p` to `q`.
fn bar(name: &'static str, p: Vec3, q: Vec3, r: f64, look: &Look) -> Option<Block> {
    sweeps::swept(name, &round(r), &[p, q], &sweeps::open(), look)
}

/// The blocks of `opening`'s canopy (`hole` its place in `wall`, the
/// plan's wall `index`; `side` as `openings::inside_side` gives it).
pub(super) fn canopy_blocks(
    plan: &Plan,
    opening: &Opening,
    hole: &Hole,
    index: usize,
    side: f32,
) -> Vec<Block> {
    let canopy = opening.canopy;
    if canopy.style == CanopyStyle::None {
        return Vec::new();
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    let out = -d.perp() * side;
    let door = opening.kind == OpeningKind::Door;
    let above = if door { ABOVE_DOOR } else { ABOVE_WINDOW };
    let top = (hole.top + above).min(wall.height - UNDER_WALL_TOP);
    if top <= hole.sill + 0.5 {
        return Vec::new();
    }
    let depth = if canopy.depth > 0.0 {
        canopy.depth
    } else {
        canopy.style.depth(door)
    };
    let face = wall.thickness / 2.0 + super::cladding::outside_reach(plan, index) + 0.005;
    let spread = match canopy.style {
        CanopyStyle::Hood | CanopyStyle::Fabric | CanopyStyle::Striped => BRACED_SPREAD,
        _ => SPREAD,
    };
    let from = (hole.from - spread).max(0.0);
    let to = (hole.to + spread).min(wall.length());
    // Walk with the wall on the left: out is the path's right.
    let towards = -d * side;
    let (start, end) = if towards.dot(d) > 0.0 {
        (from, to)
    } else {
        (to, from)
    };
    let seat = Seat {
        a: wall.start + d * start + out * face,
        b: wall.start + d * end + out * face,
        top,
        out,
        room: wall.height - top,
        low: hole.sill + 0.3 - top,
    };
    let mut blocks = Vec::new();
    match canopy.style {
        CanopyStyle::Fabric | CanopyStyle::Striped => fabric(&seat, &canopy, depth, &mut blocks),
        CanopyStyle::Metal => metal(&seat, &canopy, depth, &mut blocks),
        CanopyStyle::Hood => hood(plan, &seat, &canopy, depth, &mut blocks),
        CanopyStyle::Chains => chains(&seat, &canopy, depth, &mut blocks),
        CanopyStyle::None => {}
    }
    blocks
}

/// The frame's dark painted metal.
/// Painted sheet steel in `color`: a satin paint, not bare metal, so it
/// shows its colour in shade instead of mirroring the wall and eaves.
fn painted(color: Color3) -> Look {
    part(Material::SmoothPlastic, color, 0.0)
}

fn frame_look() -> Look {
    part(Material::Metal, Color3::new(0.12, 0.12, 0.12), 0.0)
}

/// The cloth's top seen from the awning's end (out, up): down the slope
/// from the wall, rolled round the front bar to its front. Each point with
/// the way out of the cloth there, how far round the section it is
/// (units), and how much of the sag between rafters it takes (1 at the
/// slope's middle, 0 where it's held at the wall and on the bar).
struct Section {
    points: Vec<(Vec2, Vec2, f32, f32)>,
    /// The front bar's middle, the back rail's.
    bar: Vec2,
    rail: Vec2,
    /// How far out the valance's back is.
    valance: f32,
}

fn section(depth: f32, fall: f32) -> Section {
    let k = fall / depth;
    let down = Vec2::new(1.0, -k).normalize();
    let up = down.perp();
    // The cloth's top lies on the line from the wall's top down, touching
    // the front bar's roll; its front (the valance's) is `depth` out.
    let roll = TUBE + CLOTH;
    let bar_x = depth - CLOTH - 0.003 - roll;
    let bar = Vec2::new(bar_x, -(bar_x + up.x * roll) * k - up.y * roll);
    let held = bar + up * roll;
    let rail_x = TUBE + 0.003 + up.x * roll;
    let rail = Vec2::new(rail_x, -rail_x * k) - up * roll;
    let mut points = Vec::new();
    for i in 0..=SLOPE_STEPS {
        let t = i as f32 / SLOPE_STEPS as f32;
        let p = held * t;
        points.push((
            p,
            up,
            0.0,
            (std::f32::consts::PI * t).sin().max(0.0).powf(0.8),
        ));
    }
    // Round the bar's front, to a little under its middle.
    let (from, to) = (up.y.atan2(up.x), -0.35_f32);
    for i in 1..=ROLL_STEPS {
        let a = from + (to - from) * i as f32 / ROLL_STEPS as f32;
        let n = Vec2::new(a.cos(), a.sin());
        points.push((bar + n * roll, n, 0.0, 0.0));
    }
    let mut along = 0.0;
    for i in 1..points.len() {
        along += points[i].0.distance(points[i - 1].0);
        points[i].2 = along;
    }
    Section {
        points,
        bar,
        rail,
        valance: bar.x + roll + 0.003,
    }
}

/// Where an awning's rafters are along it (units from `a`): one at each
/// end and as many between as keep them `RAFTER_SPACING` apart at most.
fn rafters(width: f32) -> Vec<f32> {
    let (first, last) = (TUBE * 1.5, width - TUBE * 1.5);
    let bays = ((last - first) / RAFTER_SPACING).ceil().max(1.0) as usize;
    (0..=bays)
        .map(|i| first + (last - first) * i as f32 / bays as f32)
        .collect()
}

/// How far the cloth sags at `u` units along, between two rafters.
fn sag(rafters: &[f32], u: f32) -> f32 {
    rafters
        .windows(2)
        .find(|pair| u >= pair[0] && u <= pair[1])
        .map_or(0.0, |pair| {
            let span = pair[1] - pair[0];
            SAG * span * (std::f32::consts::PI * (u - pair[0]) / span).sin()
        })
}

/// Pushes the quad `corners` (in turn round it) to `body` with its own
/// flat normal, facing `facing`.
fn quad(body: &mut Body, corners: [Vec3; 4], uvs: [[f32; 2]; 4], facing: Vec3) {
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or_zero();
    let (corners, uvs) = if normal.dot(facing) < 0.0 {
        (
            [corners[0], corners[3], corners[2], corners[1]],
            [uvs[0], uvs[3], uvs[2], uvs[1]],
        )
    } else {
        (corners, uvs)
    };
    let normal = normal * normal.dot(facing).signum();
    let base = body.positions.len() as u32;
    for (p, uv) in corners.iter().zip(uvs) {
        body.positions.push(p.to_array());
        body.normals.push(normal.to_array());
        body.uvs.push(uv);
    }
    body.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The cloth from `u0` to `u1` units along: its top and underside follow
/// `section`, sagging between `rafters`, with its edges closed. Its maps
/// are laid a unit to a copy of the canvas, its warp down the slope.
fn cloth(
    seat: &Seat,
    section: &Section,
    rafters: &[f32],
    (u0, u1): (f32, f32),
    look: &Look,
) -> Option<Block> {
    let mut us: Vec<f32> = vec![u0, u1];
    for pair in rafters.windows(2) {
        for i in 0..=BAY_STEPS {
            us.push(pair[0] + (pair[1] - pair[0]) * i as f32 / BAY_STEPS as f32);
        }
    }
    us.retain(|&u| u >= u0 && u <= u1);
    us.sort_by(f32::total_cmp);
    us.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let rows = section.points.len();
    let tile = 8.0;
    // Each cut's top and underside, and the way out of its top.
    let at = |u: f32, j: usize, under: bool| -> Vec3 {
        let (p, n, _, weight) = section.points[j];
        let q = p - n * (sag(rafters, u) * weight + if under { CLOTH } else { 0.0 });
        // Its underside at the wall stops on the wall's face.
        seat.at(seat.share(u), q.x.max(0.0), q.y)
    };
    let mut body = Body::default();
    for under in [false, true] {
        let base = body.positions.len() as u32;
        for (i, &u) in us.iter().enumerate() {
            for j in 0..rows {
                let p = at(u, j, under);
                // The way out by its neighbours, across and along.
                let (i0, i1) = (i.saturating_sub(1), (i + 1).min(us.len() - 1));
                let (j0, j1) = (j.saturating_sub(1), (j + 1).min(rows - 1));
                let across = at(us[i1], j, under) - at(us[i0], j, under);
                let down = at(u, j1, under) - at(u, j0, under);
                let (_, n, _, _) = section.points[j];
                let expected = seat.out.extend(0.0);
                let expected = Vec3::new(expected.x * n.x, n.y, expected.y * n.x);
                let mut normal = across.cross(down).normalize_or(expected);
                if normal.dot(expected) < 0.0 {
                    normal = -normal;
                }
                if under {
                    normal = -normal;
                }
                body.positions.push(p.to_array());
                body.normals.push(normal.to_array());
                body.uvs.push([u / tile, section.points[j].2 / tile]);
            }
        }
        for i in 1..us.len() {
            for j in 1..rows {
                let v = |i: usize, j: usize| base + (i * rows + j) as u32;
                let (a, b, c, d) = (v(i - 1, j - 1), v(i, j - 1), v(i, j), v(i - 1, j));
                // Facing out of the top (or the underside) as its corners'
                // normals do.
                let pa = Vec3::from(body.positions[a as usize]);
                let face = (Vec3::from(body.positions[b as usize]) - pa)
                    .cross(Vec3::from(body.positions[c as usize]) - pa);
                if face.dot(Vec3::from(body.normals[a as usize])) >= 0.0 {
                    body.indices.extend([a, b, c, a, c, d]);
                } else {
                    body.indices.extend([a, c, b, a, d, c]);
                }
            }
        }
    }
    // Its edges: along the wall, at the front (tucked under the bar) and
    // at each end.
    let last = rows - 1;
    let out = Vec3::new(seat.out.x, 0.0, seat.out.y);
    for i in 1..us.len() {
        let (ua, ub) = (us[i - 1], us[i]);
        let tucked = at(ua, last, false) - at(ua, last - 1, false);
        for (j, facing) in [(0, -out), (last, tucked)] {
            let uv = [
                [ua / tile, 0.0],
                [ub / tile, 0.0],
                [ub / tile, 0.01],
                [ua / tile, 0.01],
            ];
            quad(
                &mut body,
                [
                    at(ua, j, false),
                    at(ub, j, false),
                    at(ub, j, true),
                    at(ua, j, true),
                ],
                uv,
                facing,
            );
        }
    }
    let along = (seat.b - seat.a).normalize_or_zero();
    for (u, facing) in [(us[0], -along), (us[us.len() - 1], along)] {
        let facing = Vec3::new(facing.x, 0.0, facing.y);
        for j in 1..rows {
            let (va, vb) = (section.points[j - 1].2 / tile, section.points[j].2 / tile);
            quad(
                &mut body,
                [
                    at(u, j - 1, false),
                    at(u, j, false),
                    at(u, j, true),
                    at(u, j - 1, true),
                ],
                [[0.0, va], [0.0, vb], [0.01, vb], [0.01, va]],
                facing,
            );
        }
    }
    // A convex piece for each stretch between two cuts along, to collide as.
    let ends = [0, SLOPE_STEPS, last];
    for i in 1..us.len() {
        body.pieces.push(
            [us[i - 1], us[i]]
                .into_iter()
                .flat_map(|u| {
                    ends.iter()
                        .flat_map(move |&j| [(u, j, false), (u, j, true)])
                })
                .map(|(u, j, under)| at(u, j, under).to_array())
                .collect(),
        );
    }
    let path = [
        seat.at(seat.share(u0), 0.0, 0.0),
        seat.at(seat.share(u1), 0.0, 0.0),
    ];
    sweeps::block_of("CanopyCloth", body, &path, false, look)
}

/// How far up from the valance's top its foot is at `u` units along: a
/// scallop's curve (`scallops` of them across `width`) or straight.
fn valance_foot(valance: Valance, scallops: usize, width: f32, u: f32) -> f32 {
    match valance {
        Valance::Straight => -VALANCE,
        Valance::Scalloped => {
            let w = width / scallops as f32;
            let t = ((u / w).fract()).clamp(0.0, 1.0);
            -VALANCE + SCALLOP.0 * (1.0 - (std::f32::consts::PI * t).sin().max(0.0).powf(0.8))
        }
    }
}

/// Points along the valance's foot from `u0` to `u1` (units along).
fn foot_points(
    valance: Valance,
    scallops: usize,
    width: f32,
    (u0, u1): (f32, f32),
) -> Vec<(f32, f32)> {
    let steps = match valance {
        Valance::Straight => 1,
        Valance::Scalloped => (((u1 - u0) / (width / scallops as f32)) * 12.0)
            .ceil()
            .max(1.0) as usize,
    };
    let mut us: Vec<f32> = (0..=steps)
        .map(|i| u0 + (u1 - u0) * i as f32 / steps as f32)
        .collect();
    // A scallop's points, where they fall inside.
    if valance == Valance::Scalloped {
        let w = width / scallops as f32;
        us.extend(
            (1..scallops)
                .map(|k| k as f32 * w)
                .filter(|&u| u > u0 && u < u1),
        );
        us.sort_by(f32::total_cmp);
        us.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    }
    us.into_iter()
        .map(|u| (u, valance_foot(valance, scallops, width, u)))
        .collect()
}

/// `outline` (X units along from `a`, Y up from the canopy's top) made
/// `thick` thick, its back `out` units from the wall.
fn hanging(
    name: &'static str,
    seat: &Seat,
    outline: &[DVec2],
    out: f32,
    thick: f32,
    look: &Look,
) -> Option<Block> {
    let path = [seat.at(0.0, out, 0.0), seat.at(0.0, out + thick, 0.0)];
    let how = Sweep {
        flip: true,
        tile: 8.0,
        ..sweeps::open()
    };
    sweeps::swept(name, outline, &path, &how, look)
}

fn fabric(seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let fall = depth * CLOTH_FALL;
    let section = section(depth, fall);
    let width = seat.a.distance(seat.b);
    let rafters = rafters(width);
    let dyed = |color| part(Material::Fabric, color, 0.0).with_variant(Some(AWNING_CANVAS));
    let plain = dyed(canopy.color);
    let stripe = dyed(canopy.stripe_color);
    let stripes = if canopy.style == CanopyStyle::Striped {
        (width / STRIPE).round().max(1.0) as usize
    } else {
        1
    };
    // A scallop to each stripe, or as near `SCALLOP`'s width as fits.
    let scallops = if stripes > 1 {
        stripes
    } else {
        (width / SCALLOP.1).round().max(1.0) as usize
    };
    // The valance hangs from just under the front bar's middle.
    let top = section.bar.y + TUBE * 0.6;
    for i in 0..stripes {
        let span = (
            width * i as f32 / stripes as f32,
            width * (i + 1) as f32 / stripes as f32,
        );
        let look = if i % 2 == 1 { &stripe } else { &plain };
        blocks.extend(cloth(seat, &section, &rafters, span, look));
        let mut outline = vec![(span.0, top)];
        outline.extend(
            foot_points(canopy.valance, scallops, width, span)
                .into_iter()
                .map(|(u, y)| (u, top + y)),
        );
        outline.push((span.1, top));
        blocks.extend(hanging(
            "CanopyValance",
            seat,
            &poly(&outline),
            section.valance,
            CLOTH,
            look,
        ));
    }
    // The hem along the valance's foot, folded so a little thicker, and
    // the welt along its top: in the awning's own colour, as its binding.
    // It reaches a little past the valance's foot and ends, so the
    // valance's edge is inside it: faces lying in one plane flicker.
    let mut foot = foot_points(canopy.valance, scallops, width, (0.0, width));
    if let (Some(first), Some(last)) = (foot.first().copied(), foot.last().copied()) {
        foot[0].0 = first.0 - HEM_PAST;
        let n = foot.len() - 1;
        foot[n].0 = last.0 + HEM_PAST;
    }
    let mut hem: Vec<(f32, f32)> = foot.iter().map(|&(u, y)| (u, top + y - HEM_PAST)).collect();
    hem.extend(foot.iter().rev().map(|&(u, y)| (u, top + y + HEM.0)));
    blocks.extend(hanging(
        "CanopyHem",
        seat,
        &poly(&hem),
        section.valance - (HEM.1 - CLOTH) / 2.0,
        HEM.1,
        &plain,
    ));
    let welt: Vec<DVec2> = round(f64::from(WELT))
        .into_iter()
        .map(|p| p + DVec2::new(f64::from(section.valance + CLOTH / 2.0), f64::from(top)))
        .collect();
    blocks.extend(seat.along("CanopyWelt", &welt, (0.0, 1.0), &plain));
    // The frame: a rail on the wall, a bar along the front, rafters from
    // one to the other under the cloth, and an arm at each end from low
    // on the wall up to the front bar.
    let frame = frame_look();
    let tube = f64::from(TUBE);
    let (rail, bar) = (section.rail, section.bar);
    blocks.extend(bar_along("CanopyRail", seat, rail, tube, &frame));
    blocks.extend(bar_along("CanopyFrontBar", seat, bar, tube, &frame));
    for &u in &rafters {
        let along = seat.share(u);
        blocks.extend(self::bar(
            "CanopyRafter",
            seat.at(along, rail.x, rail.y),
            seat.at(along, bar.x, bar.y),
            tube,
            &frame,
        ));
    }
    let foot_y = (-fall - ARM_DROP * depth).max(seat.low);
    // With closed sides, each arm lies against its side's cloth, into
    // the welt along the side's edge, so no sky shows between them.
    let inset = if canopy.sides {
        CLOTH + TUBE * 0.8
    } else {
        rafters[0] + TUBE * 0.5
    };
    let ends = [inset, width - inset];
    let arms = foot_y < rail.y - 0.6;
    if arms {
        for &u in &ends {
            let along = seat.share(u);
            blocks.extend(self::bar(
                "CanopyArm",
                seat.at(along, TUBE + 0.01, foot_y),
                seat.at(along, bar.x - TUBE * 0.5, bar.y - TUBE * 0.4),
                tube,
                &frame,
            ));
            let half = seat.share(0.07);
            blocks.extend(seat.along(
                "CanopyPlate",
                &rect(0.0, foot_y - 0.07, 0.025, foot_y + 0.07),
                (along - half, along + half),
                &frame,
            ));
        }
    }
    if canopy.sides {
        // Cloth down each end, from under the slope and round the bar to
        // a line from the valance's foot back to the arm's foot on the wall,
        // a welt along it.
        let low = top + valance_foot(canopy.valance, scallops, width, 0.0);
        let wall_foot = if arms { foot_y } else { low };
        let mut outline: Vec<(f32, f32)> = vec![(0.0, wall_foot)];
        outline.extend(
            section
                .points
                .iter()
                .map(|&(p, n, _, _)| p - n * CLOTH)
                .map(|p| (p.x.max(0.0), p.y)),
        );
        outline.push((section.valance, low));
        let side = poly(&outline);
        let end = seat.share(CLOTH);
        blocks.extend(seat.along("CanopySide", &side, (0.0, end), &plain));
        blocks.extend(seat.along("CanopySide", &side, (1.0 - end, 1.0), &plain));
        for along in [end / 2.0, 1.0 - end / 2.0] {
            blocks.extend(self::bar(
                "CanopyWelt",
                seat.at(along, 0.01, wall_foot),
                seat.at(along, section.valance, low),
                f64::from(WELT * 0.8),
                &plain,
            ));
        }
    }
}

/// A round bar `r` across along the whole seat, its middle at `at`
/// (out, up).
fn bar_along(name: &'static str, seat: &Seat, at: Vec2, r: f64, look: &Look) -> Option<Block> {
    let outline: Vec<DVec2> = round(r)
        .into_iter()
        .map(|p| p + DVec2::new(f64::from(at.x), f64::from(at.y)))
        .collect();
    seat.along(name, &outline, (0.0, 1.0), look)
}

fn metal(seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let fall = depth * SHEET_FALL;
    let look = painted(canopy.color);
    let sheet = poly(&[
        (0.0, -SHEET),
        (depth, -fall - SHEET),
        (depth, -fall),
        (0.0, 0.0),
    ]);
    blocks.extend(seat.along("CanopySheet", &sheet, (0.0, 1.0), &look));
    // Its front lip turned down, and a flashing strip up the wall.
    let lip = rect(depth, -fall - LIP, depth + SHEET, -fall + 0.02);
    blocks.extend(seat.along("CanopyLip", &lip, (0.0, 1.0), &look));
    blocks.extend(seat.along(
        "CanopyFlashing",
        &rect(0.0, -0.005, 0.03, 0.2),
        (0.0, 1.0),
        &look,
    ));
    // Standing seams down the slope, sunk a little into the sheet.
    let width = seat.a.distance(seat.b);
    let count = (width / SEAM_SPACING).floor() as usize;
    let seam = rect(-SEAM.0 / 2.0, -0.01, SEAM.0 / 2.0, SEAM.1);
    for k in 1..=count {
        let along = k as f32 / (count + 1) as f32;
        let path = [seat.at(along, 0.03, 0.0), seat.at(along, depth, -fall)];
        blocks.extend(sweeps::swept(
            "CanopySeam",
            &seam,
            &path,
            &sweeps::open(),
            &look,
        ));
    }
    // Underneath: an edge lip turned down at each end, and painted soffit
    // panels with a joint under each seam.
    let under = |x: f32| -SHEET - fall * x / depth;
    let side = poly(&[
        (0.0, under(0.0)),
        (depth, under(depth)),
        (depth, under(depth) - EDGE_LIP),
        (0.0, under(0.0) - EDGE_LIP),
    ]);
    let edge = seat.share(EDGE);
    blocks.extend(seat.along("CanopyEdge", &side, (0.0, edge), &look));
    blocks.extend(seat.along("CanopyEdge", &side, (1.0 - edge, 1.0), &look));
    let seams: Vec<f32> = (1..=count).map(|k| k as f32 / (count + 1) as f32).collect();
    soffit(seat, canopy.color, &seams, (0.02, depth), under, blocks);
    hangers(seat, depth, -fall, blocks, |p, q, blocks| {
        blocks.extend(bar("CanopyRod", p, q, ROD, &frame_look()));
    });
}

fn hood(plan: &Plan, seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let trim = super::trim_look(&plan.settings, Material::Wood);
    let fall = depth * HOOD_FALL;
    let soffit = -fall - HOOD_SOFFIT;
    let body = poly(&[(0.0, soffit), (depth, soffit), (depth, -fall), (0.0, 0.0)]);
    blocks.extend(seat.along("CanopyHood", &body, (0.0, 1.0), &trim));
    // A metal cap over its top, a little past its front.
    let cap_look = painted(canopy.color);
    let lean = fall / depth;
    let cap = poly(&[
        (0.0, 0.0),
        (depth + 0.08, -fall - 0.08 * lean),
        (depth + 0.08, -fall - 0.08 * lean + 0.035),
        (0.0, 0.035),
    ]);
    let past = seat.share(0.05);
    blocks.extend(seat.along("CanopyCap", &cap, (-past, 1.0 + past), &cap_look));
    // A curved bracket under each end: a cove from its foot on the wall
    // out to the hood's front.
    let reach = depth * 0.92;
    let drop = depth * BRACKET_DROP;
    let mut outline = vec![(0.0, soffit - drop), (0.12, soffit - drop)];
    let (rx, ry) = (reach - 0.12, drop - 0.12);
    for i in 1..8 {
        let a = std::f32::consts::PI - std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
        outline.push((reach + rx * a.cos(), soffit - drop + ry * a.sin()));
    }
    outline.extend([(reach, soffit - 0.12), (reach, soffit), (0.0, soffit)]);
    let bracket = poly(&outline);
    let thick = seat.share(BRACKET_THICK);
    let inset = seat.share(0.05);
    blocks.extend(seat.along("CanopyBracket", &bracket, (inset, inset + thick), &trim));
    blocks.extend(seat.along(
        "CanopyBracket",
        &bracket,
        (1.0 - inset - thick, 1.0 - inset),
        &trim,
    ));
}

fn chains(seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let look = painted(canopy.color);
    blocks.extend(seat.along(
        "CanopySlab",
        &rect(0.0, -SLAB, depth, 0.0),
        (0.0, 1.0),
        &look,
    ));
    // A fascia turned down round its front and ends, and painted soffit
    // panels set up inside it, a joint between each two.
    let edge = seat.share(EDGE);
    let front = rect(depth - EDGE, -SLAB - EDGE_LIP, depth, -SLAB);
    blocks.extend(seat.along("CanopyEdge", &front, (0.0, 1.0), &look));
    let side = rect(0.0, -SLAB - EDGE_LIP, depth - EDGE, -SLAB);
    blocks.extend(seat.along("CanopyEdge", &side, (0.0, edge), &look));
    blocks.extend(seat.along("CanopyEdge", &side, (1.0 - edge, 1.0), &look));
    let width = seat.a.distance(seat.b);
    let count = (width / SEAM_SPACING).floor() as usize;
    let seams: Vec<f32> = (1..=count).map(|k| k as f32 / (count + 1) as f32).collect();
    soffit(
        seat,
        canopy.color,
        &seams,
        (0.02, depth - EDGE),
        |_| -SLAB,
        blocks,
    );
    hangers(seat, depth, 0.0, blocks, |p, q, blocks| {
        chain(p, q, blocks);
    });
}

/// The soffit under a metal or flat canopy: panels `SOFFIT` thick from
/// `x0` to `x1` out, hung just under `under(x)`, between the end lips and
/// split by a `JOINT` at each of `seams` (shares along). They are painted
/// a little lighter than the canopy, as soffit panels are, so the
/// underside doesn't read as a black slab.
fn soffit(
    seat: &Seat,
    color: Color3,
    seams: &[f32],
    (x0, x1): (f32, f32),
    under: impl Fn(f32) -> f32,
    blocks: &mut Vec<Block>,
) {
    // Matt, so it doesn't catch reflections that read as glass.
    let look = part(Material::Plastic, lighter(color), 0.0);
    let (y0, y1) = (under(x0) - 0.002, under(x1) - 0.002);
    let panel = poly(&[(x0, y0), (x1, y1), (x1, y1 - SOFFIT), (x0, y0 - SOFFIT)]);
    let (edge, joint) = (seat.share(EDGE), seat.share(JOINT) / 2.0);
    let mut cuts = vec![edge];
    for &at in seams {
        cuts.extend([at - joint, at + joint]);
    }
    cuts.push(1.0 - edge);
    for span in cuts.chunks(2) {
        if span[1] > span[0] {
            blocks.extend(seat.along("CanopySoffit", &panel, (span[0], span[1]), &look));
        }
    }
}

/// A painted soffit's colour: the canopy's, a third of the way to a light
/// grey.
fn lighter(color: Color3) -> Color3 {
    let to = |c: f32| c + (0.85 - c) * 0.33;
    Color3::new(to(color.r), to(color.g), to(color.b))
}

/// A tie rod or chain from a plate on the wall `HANGER_RISE` over the
/// canopy's back (less under a wall's top that's lower) to each front
/// corner (`front` units up there from the back top edge), `HANGER_IN` in
/// from each end.
fn hangers(
    seat: &Seat,
    depth: f32,
    front: f32,
    blocks: &mut Vec<Block>,
    mut hang: impl FnMut(Vec3, Vec3, &mut Vec<Block>),
) {
    let frame = frame_look();
    let inset = seat.share(HANGER_IN);
    let half = seat.share(PLATE.0 / 2.0);
    // Under the wall's top, if it's lower than `HANGER_RISE` over it.
    let rise = HANGER_RISE
        .min(seat.room - PLATE.0 / 2.0 - 0.05)
        .max(PLATE.0);
    for along in [inset, 1.0 - inset] {
        let plate = rect(0.0, rise - PLATE.0 / 2.0, PLATE.1, rise + PLATE.0 / 2.0);
        blocks.extend(seat.along("CanopyPlate", &plate, (along - half, along + half), &frame));
        let p = seat.at(along, PLATE.1, rise);
        let q = seat.at(along, depth - 0.1, front + 0.03);
        hang(p, q, blocks);
    }
}

/// A chain of links from `p` to `q`, each turned a quarter from the last.
fn chain(p: Vec3, q: Vec3, blocks: &mut Vec<Block>) {
    let look = frame_look();
    let way = (q - p).normalize_or_zero();
    let length = p.distance(q);
    if length < LINK.0 {
        return;
    }
    // Two ways square to the chain, for the links' flats in turn.
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
    let flat = side.cross(way).normalize_or(Vec3::Y);
    // Each link overlaps the next by its wire's width, as links do.
    let pitch = LINK.0 - 2.0 * WIRE as f32;
    let count = ((length - LINK.0) / pitch).floor() as usize + 1;
    let ring = Sweep {
        closed: true,
        joins: Joins::Mitre,
        ..Sweep::default()
    };
    for k in 0..count {
        let start = p + way * (k as f32 * pitch);
        let across = if k % 2 == 0 { side } else { flat };
        let (half_w, r) = (LINK.1 / 2.0 - WIRE as f32, LINK.1 / 2.0 - WIRE as f32);
        let a = start + way * (WIRE as f32 + r);
        let b = start + way * (LINK.0 - WIRE as f32 - r);
        // A stadium: two half circles joined by straight sides.
        let mut path = Vec::new();
        for i in 0..=LINK_STEPS {
            let t = std::f32::consts::PI * i as f32 / LINK_STEPS as f32;
            path.push(b + way * (r * t.sin()) + across * (half_w * t.cos()));
        }
        for i in 0..=LINK_STEPS {
            let t = std::f32::consts::PI * i as f32 / LINK_STEPS as f32;
            path.push(a - way * (r * t.sin()) - across * (half_w * t.cos()));
        }
        blocks.extend(sweeps::swept(
            "CanopyChain",
            &round(WIRE),
            &path,
            &ring,
            &look,
        ));
    }
}
