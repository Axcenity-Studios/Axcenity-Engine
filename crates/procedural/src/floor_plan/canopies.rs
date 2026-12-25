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

use axcenity_mesh_edit::profile::{Joins, Sweep};
use glam::DVec2;

use super::*;

/// Units the canopy reaches past each side of the opening; a door hood
/// further, so its brackets stand clear of the casing.
const SPREAD: f32 = 0.35;
const HOOD_SPREAD: f32 = 0.6;
/// Units its top is over a window's top (clear of the frame's head).
const ABOVE_WINDOW: f32 = 0.35;
/// Units its top is over a door's top (clear of the casing over it).
const ABOVE_DOOR: f32 = 0.55;
/// Units it keeps under its wall's top.
const UNDER_WALL_TOP: f32 = 0.1;
/// A fabric awning's cloth: thickness, the valance's height, how far it
/// falls for each unit out, and each stripe's width.
const CLOTH: f32 = 0.025;
const VALANCE: f32 = 0.5;
const CLOTH_FALL: f32 = 0.6;
const STRIPE: f32 = 0.6;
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
/// A chain's links: length, width and wire radius.
const LINK: (f32, f32) = (0.16, 0.09);
const WIRE: f64 = 0.018;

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

/// An opening's canopy as its PlanOpening asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Canopy {
    pub style: CanopyStyle,
    /// Units out from the wall; 0 for the style's own.
    pub depth: f32,
    /// A fabric awning's ends are closed with cloth.
    pub sides: bool,
    pub color: Color3,
    pub stripe_color: Color3,
}

impl Canopy {
    pub(super) fn of(item: &axcenity_core::Instance) -> Canopy {
        Canopy {
            style: CanopyStyle::of(item.property("Canopy")),
            depth: number(item, "CanopyDepth", 0.0).clamp(0.0, 20.0),
            sides: flag(item, "CanopySides", false),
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
    (0..8)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 8.0;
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
    let spread = if canopy.style == CanopyStyle::Hood {
        HOOD_SPREAD
    } else {
        SPREAD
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
fn frame_look() -> Look {
    part(Material::Metal, Color3::new(0.12, 0.12, 0.12), 0.0)
}

fn fabric(seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let fall = depth * CLOTH_FALL;
    // The cloth: a slope down and out, and a valance hanging at its front.
    let slope = poly(&[
        (0.0, -CLOTH),
        (depth, -fall - CLOTH),
        (depth, -fall),
        (0.0, 0.0),
    ]);
    let valance = rect(depth, -fall - VALANCE, depth + CLOTH, -fall);
    let plain = part(Material::Fabric, canopy.color, 0.0);
    let stripe = part(Material::Fabric, canopy.stripe_color, 0.0);
    let stripes = if canopy.style == CanopyStyle::Striped {
        (seat.a.distance(seat.b) / STRIPE).round().max(1.0) as usize
    } else {
        1
    };
    for i in 0..stripes {
        let span = (i as f32 / stripes as f32, (i + 1) as f32 / stripes as f32);
        let look = if i % 2 == 1 { &stripe } else { &plain };
        blocks.extend(seat.along("CanopyCloth", &slope, span, look));
        blocks.extend(seat.along("CanopyValance", &valance, span, look));
    }
    let frame = frame_look();
    // The rail along the wall it hangs from.
    blocks.extend(seat.along(
        "CanopyRail",
        &rect(0.0, -0.12, 0.08, -CLOTH),
        (0.0, 1.0),
        &frame,
    ));
    let end = seat.share(CLOTH);
    if canopy.sides {
        // Cloth down each end from under the slope to the valance's foot.
        let side = poly(&[
            (0.0, -fall - VALANCE),
            (depth, -fall - VALANCE),
            (depth, -fall - CLOTH),
            (0.0, -CLOTH),
        ]);
        blocks.extend(seat.along("CanopySide", &side, (0.0, end), &plain));
        blocks.extend(seat.along("CanopySide", &side, (1.0 - end, 1.0), &plain));
    } else {
        // Open ends show the frame: an arm down each under the cloth.
        let r = 0.03;
        for along in [seat.share(0.08), 1.0 - seat.share(0.08)] {
            let p = seat.at(along, 0.04, -CLOTH - r as f32);
            let q = seat.at(along, depth - 0.04, -fall - CLOTH - r as f32);
            blocks.extend(bar("CanopyArm", p, q, r, &frame));
        }
    }
}

fn metal(seat: &Seat, canopy: &Canopy, depth: f32, blocks: &mut Vec<Block>) {
    let fall = depth * SHEET_FALL;
    let look = part(Material::Metal, canopy.color, 0.0);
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
    let cap_look = part(Material::Metal, canopy.color, 0.0);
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
    let look = part(Material::Metal, canopy.color, 0.0);
    blocks.extend(seat.along(
        "CanopySlab",
        &rect(0.0, -SLAB, depth, 0.0),
        (0.0, 1.0),
        &look,
    ));
    hangers(seat, depth, 0.0, blocks, |p, q, blocks| {
        chain(p, q, blocks);
    });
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
        for i in 0..=4 {
            let t = std::f32::consts::PI * i as f32 / 4.0;
            path.push(b + way * (r * t.sin()) + across * (half_w * t.cos()));
        }
        for i in 0..=4 {
            let t = std::f32::consts::PI * i as f32 / 4.0;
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
