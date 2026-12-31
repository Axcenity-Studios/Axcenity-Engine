//! Porches (world building; Paul's 2026-12-23 building realism list,
//! item 4): a **PlanPorch** runs along the outside of a wall from its
//! `Start` to its `End` and reaches `Depth` out from the wall's face.
//! It makes everything a porch is built from at once:
//!
//! - a **deck** at the floor (its top level with the rooms' floors),
//!   its boards running out from the wall, closed in under its edges by a
//!   **skirt** down into the ground (`Skirt`), or standing on **piers**
//!   under its posts;
//! - **steps** down from the middle of its front to the ground, when the
//!   deck stands higher over the ground there than one step;
//! - **posts** along its front (`PostSpacing` apart at most, an odd
//!   number of bays so the steps meet the middle one) carrying a **beam**;
//! - a **shed roof** from the wall, under the main roof's eaves (or, with
//!   a level above and no roof of its own, from up at that level's floor,
//!   under its windows: [`UPPER_BAND`]), falling
//!   `RoofPitch` degrees out over the beam, in the main roof's material,
//!   with metal flashing where it meets the wall and boards up its sides;
//!   flattened if it would bring the beam lower than [`HEADROOM`] over
//!   the deck;
//! - along its outer eave the main roof's fascia, gutter and what's
//!   under its eaves, with a downspout past each end of the deck down to
//!   the ground ([`super::roof_edges::Eaves`]). The main roof's own
//!   downspouts over a porch roof stop on it.
//!
//! Its side away from the house is found from the walls: the side of
//! `Start`–`End` outside the building it runs along.
//!
//! **Simple porches** (Paul 2026-12-25: "make it something basic like
//! laying down pavement"): every part can be left out or changed on its
//! own. `Raised` off lays the floor on the ground instead (a **patio** of
//! pavers or concrete, its top a little over the highest ground under
//! it, no skirt or steps); `Posts` off leaves out the posts and beam (an
//! open patio or deck, or a roof held out from the wall); `Railings` puts
//! a railing round a raised floor's open sides, open where the steps go
//! down; `RoofShape` ([`PorchRoof`]) is the roof's shape (a shed, a
//! nearly level flat roof, a gable over its front with its ridge running
//! out from the wall, or a hip falling to its front and both ends), and
//! `MatchHouseRoof` off covers it in its own `RoofCovering`.
//!
//! A **pergola** (`RoofShape` Pergola, gap list item 9) is open: a ledger
//! on the wall, rafters from it out over the beam with rounded tails,
//! slats across their tops and curved knee braces under the beam
//! ([`pergola`]).

mod pergola;

use super::roof_edges::{Eaves, PorchSpouts};
use super::roof_faces::{FaceKind, RoofFace};
use super::roofing::Covering;
use super::roofs::{Roof, RoofShape, UnderEaves};
use super::*;

/// A porch roof's shape (`PlanPorchRoof`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PorchRoof {
    /// One slope from the wall out over the beam.
    #[default]
    Shed,
    /// Nearly level: it falls only enough to drain to its front.
    Flat,
    /// Two slopes falling to its ends from a ridge running out from the
    /// wall, a gable over its front.
    Gable,
    /// Slopes falling to its front and to both ends.
    Hip,
    /// Open: rafters from a ledger on the wall out over the beam, slats
    /// across their tops, no covering.
    Pergola,
}

impl PorchRoof {
    pub const ALL: [PorchRoof; 5] = [
        PorchRoof::Shed,
        PorchRoof::Flat,
        PorchRoof::Gable,
        PorchRoof::Hip,
        PorchRoof::Pergola,
    ];

    /// Its name, as `PlanPorchRoof` has it.
    pub fn name(self) -> &'static str {
        match self {
            PorchRoof::Shed => "Shed",
            PorchRoof::Flat => "Flat",
            PorchRoof::Gable => "Gable",
            PorchRoof::Hip => "Hip",
            PorchRoof::Pergola => "Pergola",
        }
    }

    /// From a `PlanPorchRoof` item (Shed when it's anything else).
    pub fn of(value: Option<&Value>) -> PorchRoof {
        match value {
            Some(Value::EnumItem(item)) => PorchRoof::ALL
                .into_iter()
                .find(|shape| shape.name() == item.item)
                .unwrap_or_default(),
            _ => PorchRoof::Shed,
        }
    }
}

/// One PlanPorch, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Porch {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    /// Units out from the wall's face to its posts' outside.
    pub depth: f32,
    pub deck: bool,
    /// Closed in under the deck's edges; off, piers under its posts.
    pub skirt: bool,
    pub steps: bool,
    pub deck_material: Material,
    pub deck_variant: Option<String>,
    pub deck_color: Color3,
    /// The most units between its posts' middles.
    pub post_spacing: f32,
    pub post_width: f32,
    pub post_shape: ColumnShape,
    pub post_material: Material,
    pub post_variant: Option<String>,
    pub post_color: Color3,
    pub roof: bool,
    /// Radians its roof falls, at most.
    pub roof_pitch: f32,
    // Simple porches:
    /// Its floor at the rooms' floor; off, on the ground (a patio).
    pub raised: bool,
    /// Posts along its front carrying a beam.
    pub posts: bool,
    /// A railing round a raised floor's open sides.
    pub railings: bool,
    pub roof_shape: PorchRoof,
    /// What covers its roof: `None` for the house's main roof's covering.
    pub covering: Option<Covering>,
    // Stair handles and railings at creation:
    /// How its railing is built.
    pub railing_style: super::railings::Style,
}

/// Units: how thick the deck is, and how far its edge reaches past the
/// posts' outside.
const DECK: f32 = 0.35;
const DECK_NOSE: f32 = 0.1;
/// Units: how thick the skirt under the deck is, and how far into the
/// ground under it it reaches.
const SKIRT: f32 = 0.1;
const BELOW_GROUND: f32 = 0.5;
/// The tallest a step down from the deck may be, how deep each tread
/// is, and the widest the steps are.
const STEP_HEIGHT: f32 = 0.6;
const TREAD: f32 = 1.0;
const STEPS_WIDTH: f32 = 4.0;
/// How deep its beam is.
const BEAM: f32 = 0.8;
/// Units from the deck up to the beam's underside, at least (2.1 m, a
/// door's height): the roof is flattened to keep it.
pub const HEADROOM: f32 = 6.0;
/// With a level above and no roof of its own, the most units over that
/// level's floor its roof's top ties into the wall, as a real porch's
/// ledger goes on the band over the floor: kept [`UNDER_SILLS`] under the
/// sills of that level's windows over it. Before 2026-12-30 it stayed
/// under the plan's own wall top, so a two-storey house's porch roof was
/// squeezed flat under the floor line.
pub const UPPER_BAND: f32 = 1.2;
/// Units its roof's top stays under the sills of the level above's
/// windows over it.
const UNDER_SILLS: f32 = 0.5;
/// Units its roof's top stays over the main roof's eaves' edge where it
/// rises over them.
const OVER_EAVE: f32 = 0.15;
/// How far its roof's slab reaches on into the main roof past where
/// their tops meet, hidden under it.
const INTO_MAIN: f32 = 0.3;
/// How wide the flashing is where it meets the main roof, both strips.
const FLASHING: f32 = 0.9;
/// How far past the main roof's eaves' edge the gap in its gutter for a
/// porch roof over it reaches (past the gutter's front).
const GUTTER_PAST: f32 = 1.5;
/// The flattest its roof gets, in radians (1 degree).
const FLATTEST: f32 = 0.017_453;
/// How thick its roof is.
const ROOF: f32 = 0.35;
/// Units its roof's top stays under the main roof's eaves.
const UNDER_EAVES: f32 = 0.4;
/// Units under a fascia's top that a soffit is, at least (as in
/// `roof_edges`).
const SOFFIT_DROP: f32 = 0.68;
/// Units its roof reaches past the deck's ends, at least: its downspouts
/// come down past them.
const SIDE: f32 = 0.8;
/// The radians a flat porch roof falls to its front, to drain: about 2 %.
const FLAT: f32 = 0.021;
/// Units a patio's top stands over the highest ground under it, and how
/// far it's bedded into the ground under its lowest edge.
const PATIO_UP: f32 = 0.1;
const PATIO_BED: f32 = 0.3;
/// How high a porch's railing's handrail is over its floor (a
/// PlanRailing's own Height), and how far in from the floor's open edges
/// it runs without posts.
const RAILING: f32 = 3.0;
const RAILING_IN: f32 = 0.2;
/// How thick a gable porch roof's gable over its beam is.
const PEDIMENT: f32 = 0.3;

/// Where a porch is, worked out from its plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its corner at the wall's face and its `Start` end.
    origin: Vec2,
    /// Along the wall (from `Start`'s end to `End`'s), and out from it.
    along: Vec2,
    out: Vec2,
    /// Units along the wall, and out from its face to its posts'
    /// outside.
    pub length: f32,
    pub depth: f32,
    /// Its roof: how far it reaches past the deck's ends (`side`) and
    /// past the posts (`overhang`), the height of its top at the wall's
    /// face, and the radians it falls.
    side: f32,
    overhang: f32,
    tie: f32,
    pitch: f32,
    roof: bool,
    // Simple porches:
    shape: PorchRoof,
    /// Units from the wall's middle line out to its face (0 off any wall).
    face: f32,
    /// The wall it runs along, if any (its index in the plan's walls).
    wall: Option<usize>,
    /// Where its shed roof rises over the main roof's eave to meet its
    /// slope, if it does ([`OverEave`]).
    over: Option<OverEave>,
}

/// A one-storey porch's shed roof that rises over the main roof's eave
/// and meets its slope, as a real porch roof tied into the main roof
/// does, instead of tucking in under its eaves (where, under a lower
/// wall, it can't keep its headroom). The main roof's gutter stops at
/// its sides (`roof_edges.rs`), and it's flashed where the two meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverEave {
    /// Units out from the wall's face where its top meets the main
    /// roof's (under 0: up over the wall).
    pub meet: f32,
    /// Units out from the wall's face to the main roof's eaves' edge.
    pub edge: f32,
    /// The main roof's top over the wall's face, and how much it rises
    /// for each unit in from it.
    main_top: f32,
    main_rise: f32,
}

impl OverEave {
    /// The main roof's top over `v` out from the wall's face.
    fn main_at(&self, v: f32) -> f32 {
        self.main_top - v * self.main_rise
    }
}

impl Placed {
    /// The point `u` along it and `v` out from the wall's face.
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        self.origin + self.along * u + self.out * v
    }

    /// `p` as along and out.
    fn local(&self, p: Vec2) -> (f32, f32) {
        let d = p - self.origin;
        (d.dot(self.along), d.dot(self.out))
    }

    /// The deck's outline, on the plan (anticlockwise).
    pub fn deck_outline(&self) -> [Vec2; 4] {
        let (l, d) = (self.length, self.depth + DECK_NOSE);
        [
            self.at(l, 0.0),
            self.at(0.0, 0.0),
            self.at(0.0, d),
            self.at(l, d),
        ]
    }

    /// How high its roof's top is over `v` out from the wall.
    fn roof_top(&self, v: f32) -> f32 {
        self.tie - v * self.pitch.tan()
    }

    /// How high its roof's underside is over `v` out from the wall.
    fn underside(&self, v: f32) -> f32 {
        self.roof_top(v) - thickness(self.shape) / self.pitch.cos()
    }

    /// Its roof's top over `p`, if its roof covers it.
    pub fn roof_over(&self, p: Vec2) -> Option<f32> {
        let (u, v) = self.local(p);
        (self.roof
            && u > -self.side
            && u < self.length + self.side
            && v > -0.5
            && v < self.depth + self.overhang)
            .then(|| self.top_at(u, v.max(0.0)))
    }

    /// The height of its roof's top at its eaves' edge: a gable's along
    /// its ends, the others' along the front (a hip's ends too).
    fn eave_top(&self) -> f32 {
        match self.shape {
            PorchRoof::Gable => self.tie - (self.length / 2.0 + self.side) * self.pitch.tan(),
            _ => self.roof_top(self.depth + self.overhang),
        }
    }

    /// How high its roof's top is `u` along it and `v` out from the
    /// wall.
    fn top_at(&self, u: f32, v: f32) -> f32 {
        let from_ends = (u + self.side).min(self.length + self.side - u).max(0.0);
        let ends = self.eave_top() + from_ends * self.pitch.tan();
        match self.shape {
            PorchRoof::Shed | PorchRoof::Flat | PorchRoof::Pergola => self.roof_top(v),
            PorchRoof::Hip => self.roof_top(v).min(ends),
            PorchRoof::Gable => ends.min(self.tie),
        }
    }

    /// The top of its beam, over its posts: a gable's under its slopes at
    /// the beam's ends.
    fn beam_top(&self, width: f32) -> f32 {
        match self.shape {
            PorchRoof::Gable => self.top_at(0.0, 0.0) - ROOF / self.pitch.cos(),
            _ => self.underside(self.depth - width),
        }
    }

    /// Where its roof rises over the main roof's eave, if it does.
    pub fn over_eave(&self) -> Option<OverEave> {
        self.over.filter(|_| self.roof)
    }

    /// Where the main roof's gutter stops for it on the plan
    /// (anticlockwise): from its roof's sides across the main roof's
    /// eave, when its roof rises over that.
    pub(super) fn gutter_gap(&self) -> Option<Vec<Vec2>> {
        let over = self.over_eave()?;
        let (l, s) = (self.length, self.side);
        let far = over.edge + GUTTER_PAST;
        let mut corners = vec![
            self.at(-s, -0.5),
            self.at(l + s, -0.5),
            self.at(l + s, far),
            self.at(-s, far),
        ];
        if crate::building::area(&corners) < 0.0 {
            corners.reverse();
        }
        Some(corners)
    }

    /// Its roof's shape.
    pub fn shape(&self) -> PorchRoof {
        self.shape
    }

    /// Whether it has a roof.
    pub fn has_roof(&self) -> bool {
        self.roof
    }

    /// Its roof's eaves' edge on the plan (anticlockwise, the wall's side
    /// first): from a little into the wall out past the posts by the
    /// overhang, past the floor's ends by its side reach.
    pub fn roof_outline(&self) -> [Vec2; 4] {
        let (l, s, far) = (self.length, self.side, self.depth + self.overhang);
        [
            self.at(l + s, -0.1),
            self.at(-s, -0.1),
            self.at(-s, far),
            self.at(l + s, far),
        ]
    }
}

/// How thick a porch roof of `shape` is: a pergola's rafters and the
/// slats on them, the others' slab.
fn thickness(shape: PorchRoof) -> f32 {
    match shape {
        PorchRoof::Pergola => pergola::DEPTH,
        _ => ROOF,
    }
}

/// The roof whose eaves a porch's roof tucks under and copies: the plan's
/// first.
pub(super) fn main_roof(plan: &Plan) -> Option<&Roof> {
    plan.roofs.first()
}

/// Where `porch` is on `plan`: along the outside of the wall under its
/// line (on that wall's outline, from the wall's face), else out to the
/// right of `Start`–`End`.
pub fn place(plan: &Plan, layout: &Layout, porch: &Porch) -> Option<Placed> {
    let (mut a, mut b) = (porch.start, porch.end);
    if a.distance(b) < 0.5 {
        return None;
    }
    // The outline edge it runs along, and the wall there.
    let middle = (a + b) / 2.0;
    let line = (b - a).normalize();
    let outlines = layout.outlines(plan);
    let mut found = None;
    for outline in &outlines {
        let n = outline.len();
        for i in 0..n {
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            let d = (q - p).normalize_or_zero();
            let Some(wall) = foundation::wall_along(plan, p, q) else {
                continue;
            };
            let reach = plan.walls[wall].thickness.max(1.0);
            if d.perp_dot(line).abs() > 0.05 || (middle - p).perp_dot(d).abs() > reach {
                continue;
            }
            let along = (middle - p).dot(d);
            if along < -reach || along > p.distance(q) + reach {
                continue;
            }
            found = Some((outline, i, wall));
        }
    }
    let (along, out, face, wall_top);
    let on_wall = found.map(|(_, _, wall)| wall);
    match found {
        Some((outline, i, wall)) => {
            let n = outline.len();
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            along = (q - p).normalize();
            // Anticlockwise: the outside is each edge's right.
            out = -along.perp();
            let wall = &plan.walls[wall];
            face = wall.thickness / 2.0;
            wall_top = wall.height;
            // Onto the edge's line, Start's end first along it.
            let onto = |x: Vec2| p + along * (x - p).dot(along);
            (a, b) = (onto(a), onto(b));
            if (b - a).dot(along) < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            // At a corner: out to the corner's outside where it turns
            // away (convex), back to the other wall's face where it turns
            // in.
            let length = p.distance(q);
            let turn = |prev: Vec2, here: Vec2, next: Vec2| {
                if (here - prev).perp_dot(next - here) > 0.0 {
                    face
                } else {
                    -face
                }
            };
            if (a - p).dot(along).abs() < face + JOIN {
                a = p - along * turn(outline[(i + n - 1) % n], p, q);
            }
            if (b - p).dot(along) > length - face - JOIN {
                b = q + along * turn(p, q, outline[(i + 2) % n]);
            }
        }
        None => {
            along = line;
            out = -line.perp();
            face = 0.0;
            wall_top = plan.settings.wall_height;
        }
    }
    let length = (b - a).dot(along);
    if length < 0.5 {
        return None;
    }
    let roof = main_roof(plan);
    // Its top at the wall: under the main roof's eaves (their soffit,
    // gutter or rafters' tails), or under a flat roof's slab.
    let tie = match roof {
        Some(roof) => {
            let base = if roof.base > 0.0 { roof.base } else { wall_top };
            match roof.shape {
                RoofShape::Flat => base - UNDER_EAVES,
                _ => {
                    base - (roof.overhang.max(0.0) * roof.pitch.tan()).max(SOFFIT_DROP)
                        - UNDER_EAVES
                }
            }
        }
        None => {
            let under_wall = wall_top - UNDER_EAVES;
            let reach = face.max(0.5) * 2.0;
            let to = (b - a).dot(along);
            // Along the porch's wall line, over the porch.
            let over = |p: Vec2, q: Vec2| {
                let off = |x: Vec2| (x - a).perp_dot(along).abs();
                let (s, e) = ((p - a).dot(along), (q - a).dot(along));
                off(p) < reach && off(q) < reach && s.max(e) > 0.0 && s.min(e) < to
            };
            match (&plan.level_above, on_wall) {
                // Only where that level's wall stands over this one's.
                (Some(level), Some(_)) if level.walls.iter().any(|&(p, q)| over(p, q)) => {
                    // The lowest sill over the porch.
                    let lowest = level
                        .openings
                        .iter()
                        .filter(|&&(p, q, _)| over(p, q))
                        .map(|&(_, _, sill)| sill)
                        .fold(f32::INFINITY, f32::min);
                    let band = UPPER_BAND.min(lowest - UNDER_SILLS);
                    (level.floor + band).max(under_wall)
                }
                _ => under_wall,
            }
        }
    };
    let overhang = roof.map_or(1.0, |r| r.overhang.max(0.0));
    let depth = porch.depth;
    let origin = a + out * face;
    // A shed roof rises over the main roof's eave to meet its slope.
    let over = roof
        .filter(|_| porch.roof && porch.roof_shape == PorchRoof::Shed)
        .and_then(|roof| {
            let at = |u: f32, v: f32| origin + along * u + out * v;
            over_eave(
                plan,
                layout,
                roof,
                (at, out),
                (length, face, depth),
                porch.roof_pitch,
            )
        });
    let tie = over.map_or(tie, |(tie, _)| tie);
    let over = over.map(|(_, over)| over);
    // Flattened to keep the headroom under the beam: under a gable, at
    // the beam's ends, half its length from the ridge.
    let room = tie - thickness(porch.roof_shape) / porch.roof_pitch.cos() - BEAM - HEADROOM;
    let (wanted, run) = match porch.roof_shape {
        PorchRoof::Flat => (FLAT, depth),
        PorchRoof::Gable => (porch.roof_pitch, (length / 2.0).max(0.5)),
        PorchRoof::Shed | PorchRoof::Hip => (porch.roof_pitch, depth),
        PorchRoof::Pergola => (0.0, depth),
    };
    let flattest = (room / run).atan();
    // A pergola's rafters lie level, its slats reaching past the end
    // rafters and the rafters' tails past the beam.
    let pergola = porch.roof_shape == PorchRoof::Pergola;
    let pitch = if pergola {
        0.0
    } else {
        wanted.min(flattest).max(FLATTEST)
    };
    let (side, overhang) = if pergola {
        let beam = if porch.posts { pergola::BEAM_PAST } else { 0.0 };
        (beam + pergola::SLATS_PAST, pergola::TAILS)
    } else {
        (overhang.max(SIDE), overhang)
    };
    Some(Placed {
        origin,
        along,
        out,
        length,
        depth,
        side,
        overhang,
        tie,
        pitch,
        roof: porch.roof,
        shape: porch.roof_shape,
        face,
        wall: on_wall,
        over,
    })
}

/// Where a shed porch roof of `pitch` (at `depth` out from the wall's
/// face, `length` along it; `at(u, v)` the point `u` along it and `v`
/// out, `face` the wall's half thickness) rises over the eave of `roof`
/// to meet its slope: the height of its top at the wall's face, and how
/// it meets. Its eave is as low as keeps its headroom, and no lower than
/// keeps its top [`OVER_EAVE`] over the main roof's eaves' edge. None
/// where the wall isn't under an eave of `roof` (a gable end, a flat
/// roof), or the main slope isn't steeper than it.
fn over_eave(
    plan: &Plan,
    layout: &Layout,
    roof: &Roof,
    (at, out): (impl Fn(f32, f32) -> Vec2, Vec2),
    (length, face, depth): (f32, f32, f32),
    pitch: f32,
) -> Option<(f32, OverEave)> {
    if matches!(roof.shape, RoofShape::Flat) || roof.overhang < 0.1 {
        return None;
    }
    let faces = super::roof_faces(plan, &layout.roof_outlines(plan, roof), roof);
    // The slope over the wall at the porch's middle, a unit in past the
    // wall's middle line.
    let inside = at(length / 2.0, -face - 1.0);
    let slope = faces.iter().find(|f| {
        f.kind == FaceKind::Slope && {
            let [a, b, c] = f.corners.map(|p| Vec2::new(p.x, p.z));
            let side = |p: Vec2, q: Vec2| (q - p).perp_dot(inside - p);
            let (x, y, z) = (side(a, b), side(b, c), side(c, a));
            (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
        }
    })?;
    let n = (slope.corners[1] - slope.corners[0]).cross(slope.corners[2] - slope.corners[0]);
    if n.y.abs() < 1e-4 {
        return None;
    }
    // Its plane's height over `v` out from the wall's face.
    let origin = slope.corners[0];
    let height = |v: f32| {
        let p = at(length / 2.0, v);
        origin.y - (n.x * (p.x - origin.x) + n.z * (p.y - origin.z)) / n.y
    };
    let rise = height(0.0) - height(1.0);
    // Its eave along the wall: the slope climbs straight in from it.
    let climbs = Vec2::new(slope.up_slope.x, slope.up_slope.z).normalize_or_zero();
    let tan = pitch.tan();
    if climbs.dot(-out) < 0.95 || rise < tan + 0.1 {
        return None;
    }
    let edge = roof.overhang;
    let thick = ROOF / pitch.cos();
    let lowest = HEADROOM + BEAM + thick;
    let over = height(edge) + OVER_EAVE - (depth - edge) * tan;
    let tie = lowest.max(over) + depth * tan;
    let meet = (height(0.0) - tie) / (rise - tan);
    // Not past the top of the slope (up over a ridge or hip).
    let top = faces
        .iter()
        .filter(|f| f.kind == FaceKind::Slope && f.normal.dot(slope.normal) > 0.999)
        .flat_map(|f| f.corners)
        .map(|p| (Vec2::new(p.x, p.z) - at(0.0, 0.0)).dot(out))
        .fold(f32::INFINITY, f32::min);
    (meet > top + 0.5 && meet < edge).then_some((
        tie,
        OverEave {
            meet,
            edge,
            main_top: height(0.0),
            main_rise: rise,
        },
    ))
}

/// Every porch on `plan` that has a covered roof (not a pergola's open
/// one, which rain falls through), placed.
pub(super) fn roofed(plan: &Plan) -> Vec<Placed> {
    let covered = |p: &&Porch| p.roof && p.roof_shape != PorchRoof::Pergola;
    if !plan.porches.iter().any(|p| covered(&p)) {
        return Vec::new();
    }
    let layout = Layout::of(plan);
    plan.porches
        .iter()
        .filter(covered)
        .filter_map(|p| place(plan, &layout, p))
        .collect()
}

/// A box `size` big round `center`, its X along `x` and Y along `y`
/// (square to each other).
fn oriented(
    name: &'static str,
    center: Vec3,
    (x, y): (Vec3, Vec3),
    size: Vec3,
    look: &Look,
) -> Block {
    let z = x.cross(y);
    Block {
        name,
        center,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)),
        size,
        look: look.clone(),
    }
}

/// Where a porch's posts go and whether it has steps.
struct Bays {
    /// How far along it each post's middle is.
    post_spots: Vec<f32>,
    steps: bool,
    steps_width: f32,
    /// How far the ground under the middle of its front is below the
    /// floor.
    rise: f32,
}

/// The posts: an odd number of bays when there are steps, so they meet
/// the middle one.
fn bays(plan: &Plan, at: &Placed, porch: &Porch, w: f32) -> Bays {
    let (l, d) = (at.length, at.depth);
    let span = (l - w).max(0.0);
    let mut bays = ((span / porch.post_spacing).ceil() as usize).max(1);
    let rise = -[at.at(l / 2.0, d), at.at(l / 2.0, d + DECK_NOSE + TREAD)]
        .iter()
        .map(|&p| plan.ground_at(p))
        .fold(f32::MAX, f32::min);
    let steps = porch.deck && porch.raised && porch.steps && rise > STEP_HEIGHT;
    if steps && bays.is_multiple_of(2) {
        bays += 1;
    }
    let bay = span / bays as f32;
    Bays {
        post_spots: (0..=bays).map(|k| w / 2.0 + bay * k as f32).collect(),
        steps,
        steps_width: STEPS_WIDTH.min(bay - w - 0.4).max(1.0),
        rise,
    }
}

/// Whether a porch's floor (its deck or patio) lies at `p`, on the plan:
/// a door there steps out onto it, not onto a stoop of its own.
pub(super) fn floor_at(plan: &Plan, layout: &Layout, p: Vec2) -> bool {
    plan.porches
        .iter()
        .filter(|porch| porch.deck)
        .filter_map(|porch| place(plan, layout, porch))
        .any(|at| {
            let (u, v) = at.local(p);
            (0.0..=at.length).contains(&u) && (-0.5..=at.depth + DECK_NOSE).contains(&v)
        })
}

/// The stretches of the outside face from `a` to `b` (along the wall)
/// that a raised porch's deck lies against, as from and to along it: the
/// wall's plinth stops at the deck's top there (the floor's) and its
/// cladding comes down to it, as a porch floor covers the foundation.
pub(super) fn decks_along(plan: &Plan, layout: &Layout, a: Vec2, b: Vec2) -> Vec<(f32, f32)> {
    let length = a.distance(b);
    if length < 1e-3 {
        return Vec::new();
    }
    let d = (b - a) / length;
    plan.porches
        .iter()
        .filter(|porch| porch.deck && porch.raised)
        .filter_map(|porch| place(plan, layout, porch))
        .filter_map(|at| {
            // Along this face, against it, and reaching out of it.
            let close = (at.origin - a).perp_dot(d).abs() < 0.3;
            let away = at.out.dot(d.perp()).abs() > 0.99;
            if !(close && away && at.along.dot(d).abs() > 0.99) {
                return None;
            }
            let (p, q) = ((at.origin - a).dot(d), (at.at(at.length, 0.0) - a).dot(d));
            let (from, to) = (p.min(q).max(0.0), p.max(q).min(length));
            (to - from > 0.05).then_some((from, to))
        })
        .collect()
}

/// What `porch` makes.
pub fn porch_blocks(plan: &Plan, layout: &Layout, porch: &Porch) -> Vec<Block> {
    let Some(at) = place(plan, layout, porch) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let deck = part(porch.deck_material, porch.deck_color, 0.0)
        .with_variant(porch.deck_variant.as_deref());
    let (l, d, w) = (at.length, at.depth, porch.post_width.min(at.depth / 2.0));
    let lowest = |points: &[Vec2]| {
        points
            .iter()
            .map(|&p| plan.ground_at(p))
            .fold(f32::MAX, f32::min)
    };
    // Along a stretch, every unit or so.
    let along_line = |p: Vec2, q: Vec2| {
        let n = (p.distance(q).ceil() as usize).clamp(1, 64);
        (0..=n)
            .map(|k| p.lerp(q, k as f32 / n as f32))
            .collect::<Vec<_>>()
    };
    let raised = porch.raised;
    let Bays {
        post_spots,
        steps,
        steps_width,
        rise,
    } = bays(plan, &at, porch, w);
    // What the posts stand on: the floor, a patio's top, or the ground.
    let mut floor = 0.0;

    if porch.deck && !raised {
        // A patio: a level slab on the ground, its top a little over the
        // highest ground under it (never over the rooms' floor where
        // there's room under it), bedded into the lowest.
        let corners = at.deck_outline();
        let mut under = Vec::new();
        for k in 0..4 {
            under.extend(along_line(corners[k], corners[(k + 1) % 4]));
        }
        under.push(at.at(l / 2.0, (d + DECK_NOSE) / 2.0));
        let high = under
            .iter()
            .map(|&p| plan.ground_at(p))
            .fold(f32::MIN, f32::max);
        let top = (high + PATIO_UP).min(0.0).max(high + 0.03);
        let bottom = lowest(&under).min(top) - PATIO_BED;
        out.push(Block {
            name: "Patio",
            center: lift(at.at(l / 2.0, (d + DECK_NOSE) / 2.0), (top + bottom) / 2.0),
            rotation: turn(at.along),
            size: Vec3::new(l, top - bottom, d + DECK_NOSE),
            look: deck.clone(),
        });
        floor = top;
    }
    if porch.deck && raised {
        // Its boards run out from the wall.
        let (from, to) = (0.0, d + DECK_NOSE);
        let middle = at.at(l / 2.0, (from + to) / 2.0);
        out.push(Block {
            name: "Deck",
            center: lift(middle, -DECK / 2.0),
            rotation: turn(at.along),
            size: Vec3::new(l, DECK, to - from),
            look: deck.clone(),
        });
        let below = -DECK;
        let skirt_look = plan
            .settings
            .plinth
            .as_ref()
            .map(|(_, layer)| {
                part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref())
            })
            .or_else(|| {
                plan.settings
                    .foundation
                    .as_ref()
                    .map(|f| part(f.material, f.color, 0.0))
            })
            .unwrap_or_else(|| part(Material::Concrete, Color3::new(0.62, 0.62, 0.6), 0.0));
        if porch.skirt {
            // Round its three open sides, under the deck's edge.
            let sides = [
                ((0.0, d - SKIRT), (l, d)),
                ((0.0, 0.0), (SKIRT, d - SKIRT)),
                ((l - SKIRT, 0.0), (l, d - SKIRT)),
            ];
            for ((u0, v0), (u1, v1)) in sides {
                let (p, q) = (at.at(u0, (v0 + v1) / 2.0), at.at(u1, (v0 + v1) / 2.0));
                let (p2, q2) = (at.at((u0 + u1) / 2.0, v0), at.at((u0 + u1) / 2.0, v1));
                let mut under = along_line(p, q);
                under.extend(along_line(p2, q2));
                let bottom = lowest(&under).min(below) - BELOW_GROUND;
                if below - bottom < 0.01 {
                    continue;
                }
                let centre = at.at((u0 + u1) / 2.0, (v0 + v1) / 2.0);
                out.push(Block {
                    name: "Skirt",
                    center: lift(centre, (below + bottom) / 2.0),
                    rotation: turn(at.along),
                    size: Vec3::new(u1 - u0, below - bottom, v1 - v0),
                    look: skirt_look.clone(),
                });
            }
        } else {
            // A pier under each post (or where one would stand).
            let pier = w * 1.4;
            for &u in &post_spots {
                let centre = at.at(u, d - w / 2.0);
                let corners = [
                    centre + (at.along + at.out) * pier / 2.0,
                    centre - (at.along + at.out) * pier / 2.0,
                    centre + (at.along - at.out) * pier / 2.0,
                    centre - (at.along - at.out) * pier / 2.0,
                ];
                let bottom = lowest(&corners).min(below) - BELOW_GROUND;
                out.push(Block {
                    name: "Pier",
                    center: lift(centre, (below + bottom) / 2.0),
                    rotation: turn(at.along),
                    size: Vec3::new(pier, below - bottom, pier),
                    look: skirt_look.clone(),
                });
            }
        }
        if steps {
            // Down from the deck's front, each the same height, each
            // filled in down into the ground.
            let count = (rise / STEP_HEIGHT).ceil() as usize;
            let step = rise / count as f32;
            let width = steps_width;
            for k in 1..count {
                let top = -(k as f32) * step;
                let (v0, v1) = (
                    d + DECK_NOSE + TREAD * (k - 1) as f32,
                    d + DECK_NOSE + TREAD * k as f32,
                );
                let corners = [
                    at.at(l / 2.0 - width / 2.0, v0),
                    at.at(l / 2.0 + width / 2.0, v0),
                    at.at(l / 2.0 - width / 2.0, v1),
                    at.at(l / 2.0 + width / 2.0, v1),
                ];
                let bottom = lowest(&corners).min(top) - BELOW_GROUND;
                out.push(Block {
                    name: "Step",
                    center: lift(at.at(l / 2.0, (v0 + v1) / 2.0), (top + bottom) / 2.0),
                    rotation: turn(at.out),
                    size: Vec3::new(v1 - v0, top - bottom, width),
                    look: deck.clone(),
                });
            }
        }
        if porch.railings {
            porch_railings(&mut out, &at, porch, (w, steps.then_some(steps_width)));
        }
    }

    // The posts up to the beam, and the beam along them.
    if porch.posts {
        let beam_top = at.beam_top(w);
        let post_top = beam_top - BEAM;
        for &u in &post_spots {
            let column = Column {
                id: porch.id,
                at: at.at(u, d - w / 2.0),
                base: floor,
                height: (post_top - floor).max(0.5),
                width: w,
                shape: porch.post_shape,
                trim: true,
                material: porch.post_material,
                variant: porch.post_variant.clone(),
                color: porch.post_color,
            };
            out.extend(structure::column_blocks(plan, &column));
        }
        // (A pergola's beam is its own: past the end posts, its ends
        // rounded off as its rafters' tails are.)
        let beam = Beam {
            id: porch.id,
            start: at.at(0.0, d - w / 2.0),
            end: at.at(l, d - w / 2.0),
            top: beam_top,
            depth: BEAM,
            width: w,
            material: porch.post_material,
            variant: porch.post_variant.clone(),
            color: porch.post_color,
        };
        if !(porch.roof && porch.roof_shape == PorchRoof::Pergola) {
            out.extend(structure::beam_blocks(plan, &beam));
        }
    }

    if porch.roof {
        match porch.roof_shape {
            PorchRoof::Shed | PorchRoof::Flat => roof_blocks(&mut out, plan, &at, porch),
            PorchRoof::Gable | PorchRoof::Hip => pitched_roof(&mut out, plan, &at, porch, w),
            PorchRoof::Pergola => {
                let posts = if porch.posts { &post_spots[..] } else { &[] };
                pergola::blocks(&mut out, (plan, layout), &at, porch, (w, posts));
            }
        }
        if porch.roof_shape != PorchRoof::Pergola {
            super::roof_edges::line_undersides(&mut out, &super::roof_edges::soffit_look(plan));
        }
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// A railing round a raised porch's open sides: up each end from the
/// wall and along its front, along the posts' middle line when it has
/// posts (the rails running between them), else a little in from the
/// floor's edges with a post of its own at each corner and end. `steps`
/// is how wide the gap for its steps is in the middle of its front.
fn porch_railings(
    out: &mut Vec<Block>,
    at: &Placed,
    porch: &Porch,
    (w, steps): (f32, Option<f32>),
) {
    let look = part(porch.post_material, porch.post_color, 0.0)
        .with_variant(porch.post_variant.as_deref());
    let runs = railing_runs(at, porch, (w, steps));
    let mut rails = super::railings::Rails::new(out, &look, RAILING);
    rails.style = porch.railing_style;
    for &(a, b) in &runs {
        if !porch.posts {
            rails.post(a, 0.0);
            rails.post(b, 0.0);
        }
        rails.level(a, b, 0.0);
    }
}

/// Where a porch's railing runs, on the plan (see [`porch_railings`]).
fn railing_runs(at: &Placed, porch: &Porch, (w, steps): (f32, Option<f32>)) -> Vec<(Vec2, Vec2)> {
    let (l, d) = (at.length, at.depth);
    let inset = if porch.posts { w / 2.0 } else { RAILING_IN };
    let front = d - inset;
    let mut runs = vec![(at.at(inset, 0.0), at.at(inset, front))];
    match steps {
        Some(gap) => runs.extend([
            (at.at(inset, front), at.at(l / 2.0 - gap / 2.0, front)),
            (at.at(l / 2.0 + gap / 2.0, front), at.at(l - inset, front)),
        ]),
        None => runs.push((at.at(inset, front), at.at(l - inset, front))),
    }
    runs.push((at.at(l - inset, front), at.at(l - inset, 0.0)));
    runs
}

/// What a porch is seen from above, for a plan drawing: worked out as
/// [`porch_blocks`] builds it, on the ground the plan stands on.
#[derive(Clone, Debug, PartialEq)]
pub struct PorchView {
    /// Its floor's outline, if it has one (anticlockwise, from the wall),
    /// and whether it's a patio on the ground.
    pub floor: Option<[Vec2; 4]>,
    pub patio: bool,
    /// Along the wall, and out from it.
    pub along: Vec2,
    pub out: Vec2,
    /// Its posts' middles, how wide they are and their shape.
    pub posts: Vec<Vec2>,
    pub post_width: f32,
    pub post_shape: ColumnShape,
    /// Its beam along the posts, and its railings' runs.
    pub beam: Option<(Vec2, Vec2)>,
    pub railings: Vec<(Vec2, Vec2)>,
    /// Its roof's eaves' edge, and the lines its slopes meet along (a
    /// gable's ridge, a hip's hips).
    pub roof: Option<[Vec2; 4]>,
    pub creases: Vec<(Vec2, Vec2)>,
}

/// `porch` seen from above ([`PorchView`]), `None` where it isn't placed.
pub fn porch_view(plan: &Plan, layout: &Layout, porch: &Porch) -> Option<PorchView> {
    let at = place(plan, layout, porch)?;
    let (l, d, w) = (at.length, at.depth, porch.post_width.min(at.depth / 2.0));
    let Bays {
        post_spots,
        steps,
        steps_width,
        ..
    } = bays(plan, &at, porch, w);
    let posts = if porch.posts {
        post_spots.iter().map(|&u| at.at(u, d - w / 2.0)).collect()
    } else {
        Vec::new()
    };
    let (s, far) = (at.side, d + at.overhang);
    let creases = match (porch.roof, at.shape) {
        (true, PorchRoof::Gable) => vec![(at.at(l / 2.0, 0.0), at.at(l / 2.0, far))],
        (true, PorchRoof::Hip) => {
            // Equal slopes: in at 45° from the front corners, to the wall
            // or to where they meet, and a ridge on to the wall from there.
            let run = far + 0.1;
            let half = l / 2.0 + s;
            if half >= run {
                vec![
                    (at.at(-s, far), at.at(-s + run, -0.1)),
                    (at.at(l + s, far), at.at(l + s - run, -0.1)),
                ]
            } else {
                let meet = at.at(l / 2.0, far - half);
                vec![
                    (at.at(-s, far), meet),
                    (at.at(l + s, far), meet),
                    (meet, at.at(l / 2.0, 0.0)),
                ]
            }
        }
        _ => Vec::new(),
    };
    Some(PorchView {
        floor: porch.deck.then(|| at.deck_outline()),
        patio: !porch.raised,
        along: at.along,
        out: at.out,
        posts,
        post_width: w,
        post_shape: porch.post_shape,
        beam: porch
            .posts
            .then(|| (at.at(0.0, d - w / 2.0), at.at(l, d - w / 2.0))),
        railings: if porch.deck && porch.raised && porch.railings {
            railing_runs(&at, porch, (w, steps.then_some(steps_width)))
        } else {
            Vec::new()
        },
        roof: porch.roof.then(|| at.roof_outline()),
        creases,
    })
}

/// How `porch`'s roof is covered: as the house's main roof (its covering,
/// or its own material; the levels above's roof when its own level has
/// none), or in its own `RoofCovering` over the main roof's material and
/// colour.
fn roof_look(plan: &Plan, porch: &Porch) -> Look {
    match covering_roof(plan, porch) {
        Some(roof) => super::roofing::look(&roof),
        None => part(Material::Slate, Color3::new(0.32, 0.3, 0.32), 0.0),
    }
}

/// The roof whose covering `porch`'s roof is in ([`roof_look`]): none for
/// the plain slate a porch has with no roof to copy.
fn covering_roof(plan: &Plan, porch: &Porch) -> Option<Roof> {
    // On a ground floor whose roof is upstairs, that roof.
    let main = main_roof(plan).or(plan.roof_above.as_ref());
    match (porch.covering, main) {
        (Some(covering), Some(main)) => Some(Roof {
            covering,
            // A covering of its own in its own usual colour.
            color: if covering == Covering::Plain {
                main.color
            } else {
                covering.color()
            },
            ..main.clone()
        }),
        (Some(covering), None) if covering.material_file().is_some() => Some(Roof {
            covering,
            color: covering.color(),
            ..stand_in_roof(porch.id, FLATTEST, 1.0)
        }),
        // Roofing materials: the main roof's covering.
        (None, Some(main)) => Some(main.clone()),
        _ => None,
    }
}

/// The raised seams and eaves' ends of `porch`'s covering over its
/// slopes `faces`, as the house's roof has them (`roofing::blocks`).
fn covering_blocks(out: &mut Vec<Block>, plan: &Plan, porch: &Porch, faces: &[RoofFace]) {
    if let Some(roof) = covering_roof(plan, porch)
        && roof.covering != Covering::Plain
    {
        out.extend(super::roofing::blocks(plan, &roof, faces, &[]));
    }
}

/// The roof a porch's eaves copy when the plan has none of its own.
fn stand_in_roof(id: InstanceId, pitch: f32, overhang: f32) -> Roof {
    Roof {
        id,
        shape: RoofShape::Shed,
        pitch,
        height: 0.0,
        lower_pitch: 0.0,
        break_height: 0.0,
        parapet: 0.0,
        overhang,
        thickness: ROOF,
        material: Material::Slate,
        variant: None,
        color: Color3::new(0.32, 0.3, 0.32),
        base: 0.0,
        fascia: true,
        gutters: true,
        splash_blocks: true,
        under_eaves: UnderEaves::Boxed,
        ridge_caps: false,
        flashing: false,
        brackets: None,
        gable_accent: None,
        covering: Covering::Plain,
        belly_band: false,
        trim: Default::default(),
        gutter_layout: super::roof_edges::GutterLayout::Automatic,
        downspouts: Default::default(),
        outline: Vec::new(),
        gable_points: None,
        against: Vec::new(),
    }
}

/// The roof whose fascia, gutters and soffits a porch roof's eaves copy:
/// the main roof's, without its eave brackets or gable ornaments.
fn eaves_roof(plan: &Plan, at: &Placed, porch: &Porch) -> Roof {
    let roof = main_roof(plan)
        .cloned()
        .unwrap_or_else(|| stand_in_roof(porch.id, at.pitch, at.overhang));
    Roof {
        brackets: None,
        gable_accent: None,
        // Not the main roof's hand-drawn outline or gable ends: the
        // porch's are its own.
        outline: Vec::new(),
        gable_points: None,
        against: Vec::new(),
        ..roof
    }
}

/// A gable or hip porch roof: its slopes over the eaves' edge, the
/// wall's edge standing still (so they meet the wall square), mitred
/// where they meet; flashing up the wall over their top edges; a gable
/// over the beam and boards up its rakes; and its eaves' trims.
fn pitched_roof(out: &mut Vec<Block>, plan: &Plan, at: &Placed, porch: &Porch, w: f32) {
    let look = roof_look(plan, porch);
    let (l, d, s, o) = (at.length, at.depth, at.side, at.overhang);
    let tan = at.pitch.tan();
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let edge = at.roof_outline();
    let gable = at.shape == PorchRoof::Gable;
    // Which edges slope: never the wall's; a gable's front stands still
    // too (its gable end).
    let speeds = if gable {
        [0.0, 1.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 1.0, 1.0]
    };
    let eave_top = at.eave_top();
    let height = |t: f32| eave_top + t * tan;
    let mut tops = Vec::new();
    let mut faces = Vec::new();
    for (corners, i) in super::roofs::slopes(&edge, &speeds) {
        if is_upright(&corners) {
            continue;
        }
        let top = corners.map(|(p, t)| lift(p, height(t)));
        let (a, b) = (edge[i], edge[(i + 1) % 4]);
        let inward = (b - a).normalize_or_zero().perp();
        let up_slope = (Vec3::new(inward.x, 0.0, inward.y) + Vec3::Y * tan).normalize_or_zero();
        faces.push(RoofFace {
            corners: top,
            kind: FaceKind::Slope,
            edge: i,
            eave: [lift(a, eave_top), lift(b, eave_top)],
            up_slope,
            normal: {
                let n = (top[1] - top[0]).cross(top[2] - top[0]).normalize_or_zero();
                if n.y < 0.0 { -n } else { n }
            },
            climbed: 0.0,
        });
        tops.push(top);
    }
    let first = out.len();
    super::roof_slabs::mitred_slabs(out, &tops, ROOF, &look);
    // Roofing materials: its courses run from each slope's eave.
    super::roofing::lay_all(&mut out[first..], &faces, ROOF);
    covering_blocks(out, plan, porch, &faces);

    let out_from = Vec3::new(at.out.x, 0.0, at.out.y);
    let metal = part(Material::Metal, Color3::new(0.22, 0.23, 0.25), 0.0);
    let trim = part(Material::Plastic, plan.settings.trim_color, 0.0);
    let roof = eaves_roof(plan, at, porch);
    for face in &faces {
        let normal = face.normal;
        for k in 0..3 {
            let (a, b) = (face.corners[k], face.corners[(k + 1) % 3]);
            let along = (b - a).normalize_or_zero();
            let length = a.distance(b);
            if length < 0.05 {
                continue;
            }
            let v = |p: Vec3| at.local(Vec2::new(p.x, p.z)).1;
            if v(a) < 0.0 && v(b) < 0.0 {
                // Flashing up the wall's face over the slope's top edge.
                let mut up = along.cross(out_from);
                if up.y < 0.0 {
                    up = -up;
                }
                out.push(oriented(
                    "Flashing",
                    (a + b) / 2.0 + out_from * 0.13 + up * 0.15,
                    (along, up),
                    Vec3::new(length, 0.5, 0.04),
                    &metal,
                ));
            } else if gable
                && roof.fascia
                && v(a) > d + o - 0.01
                && v(b) > d + o - 0.01
                && (a.y - b.y).abs() > 0.01
            {
                // A board up the rake over the gable, as deep as the
                // eaves' fascia, which runs on to its faces.
                let rake = oriented(
                    "RakeBoard",
                    (a + b) / 2.0 + out_from * 0.1 + normal * (0.05 - 0.3),
                    (out_from, normal),
                    Vec3::new(0.2, 0.6, length),
                    &trim,
                );
                out.push(rake);
            }
        }
    }
    if gable {
        // The gable over the beam, up to the slopes' underside, in the
        // finish of the wall it's against.
        let v = d - w / 2.0;
        let foot = at.beam_top(w);
        let peak = at.top_at(l / 2.0, v) - ROOF / at.pitch.cos();
        if peak - foot > 0.05 {
            let wall = super::gables::gable_look(plan, (at.at(0.0, -at.face), at.at(l, -at.face)));
            let [a, b, c] = [
                lift(at.at(0.0, v), foot),
                lift(at.at(l, v), foot),
                lift(at.at(l / 2.0, v), peak),
            ];
            for (center, rotation, size) in triangle_wedges(a, b, c, PEDIMENT) {
                out.push(Block {
                    name: "Gable",
                    center,
                    rotation,
                    size,
                    look: as_wedge(&wall),
                });
            }
        }
    }
    // Its eaves: along the front and both ends (a hip), or along both
    // ends (a gable), over the posts' outside and in from the roof's
    // ends by the overhang.
    let (near, far) = (s - o, if gable { d + o } else { d });
    let outer = [
        at.at(l + near, 0.0),
        at.at(-near, 0.0),
        at.at(-near, far),
        at.at(l + near, far),
    ];
    let ends = if gable {
        [true, false, true, false]
    } else {
        [true, false, false, false]
    };
    let eaves = Eaves {
        outer: &outer,
        ends: &ends,
        overhang: o,
        top: eave_top,
        base: eave_top + o * tan - ROOF / at.pitch.cos(),
        pitch: at.pitch,
        porch: Some(PorchSpouts::IN_FROM_ENDS),
        beside: &[],
        keep_out: &[],
    };
    eaves.blocks(out, plan, &roof);
}

/// The porch's roof: its slab, flashing where it meets the wall, boards up
/// its sides, and its eave's trims.
fn roof_blocks(out: &mut Vec<Block>, plan: &Plan, at: &Placed, porch: &Porch) {
    let look = roof_look(plan, porch);
    let (l, d, side, o) = (at.length, at.depth, at.side, at.overhang);
    let (cos, sin) = (at.pitch.cos(), at.pitch.sin());
    let along = Vec3::new(at.along.x, 0.0, at.along.y);
    let out_from = Vec3::new(at.out.x, 0.0, at.out.y);
    // Down the slope, and square to it, upwards.
    let slope = out_from * cos - Vec3::Y * sin;
    let mut up = along.cross(slope);
    if up.y < 0.0 {
        up = -up;
    }
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    // From a little into the wall (or into the main roof's slope, where
    // it meets that) out past the posts by the overhang.
    let over = at.over_eave();
    let (v0, v1) = (over.map_or(-0.1, |over| over.meet - INTO_MAIN), d + o);
    let vm = (v0 + v1) / 2.0;
    let on_top = |u: f32, v: f32| lift(at.at(u, v), at.roof_top(v));
    let span = (v1 - v0) / cos;
    // Roofing materials: its courses run from its eave, as the main roof's.
    out.push(super::roofing::lay_from_eave(
        &oriented(
            "Roof",
            on_top(l / 2.0, vm) - up * (ROOF / 2.0),
            (along, up),
            Vec3::new(l + 2.0 * side, ROOF, span),
            &look,
        ),
        on_top(0.0, v1),
        -slope,
    ));
    // Its seams down the slope: its top as two triangles, from the eave.
    let corner = |u: f32, v: f32| on_top(u, v);
    let (u0, u1) = (-side, l + side);
    let eave = [corner(u0, v1), corner(u1, v1)];
    let faces = [
        [corner(u0, v1), corner(u1, v1), corner(u1, v0)],
        [corner(u0, v1), corner(u1, v0), corner(u0, v0)],
    ]
    .map(|corners| RoofFace {
        corners,
        kind: FaceKind::Slope,
        edge: 0,
        eave,
        up_slope: -slope,
        normal: up,
        climbed: 0.0,
    });
    covering_blocks(out, plan, porch, &faces);
    let metal = part(Material::Metal, Color3::new(0.22, 0.23, 0.25), 0.0);
    if let Some(over) = over {
        meet_main(out, plan, at, &over, &metal);
    } else {
        // Flashing up the wall's face over the roof's top edge.
        out.push(Block {
            name: "Flashing",
            center: lift(at.at(l / 2.0, 0.03), at.tie + 0.15),
            rotation: turn(at.along),
            size: Vec3::new(l + 2.0 * side, 0.5, 0.04),
            look: metal,
        });
    }
    let roof = eaves_roof(plan, at, porch);
    if roof.fascia {
        // Boards up its sides, over the slab's ends, as deep out as the
        // eave's fascia, which runs on to their faces.
        let trim = part(Material::Plastic, plan.settings.trim_color, 0.0);
        for u in [-side - 0.1, l + side + 0.1] {
            out.push(oriented(
                "RakeBoard",
                on_top(u, vm) + up * (0.05 - 0.3),
                (along, up),
                Vec3::new(0.2, 0.6, span),
                &trim,
            ));
        }
    }
    // Its downspouts: down the outer side of the end posts, or with no
    // posts a little in from its eave's ends.
    let spouts = if porch.posts {
        PorchSpouts::beside_posts(side, porch.post_width.min(d / 2.0))
    } else {
        PorchSpouts::IN_FROM_ENDS
    };
    // Its eave: along the posts' outside, its ends past the deck's.
    let outer = [
        at.at(l + side, 0.0),
        at.at(-side, 0.0),
        at.at(-side, d),
        at.at(l + side, d),
    ];
    let eaves = Eaves {
        outer: &outer,
        ends: &[true, true, false, true],
        overhang: o,
        top: at.roof_top(d + o),
        base: at.underside(d),
        pitch: at.pitch,
        porch: Some(spouts),
        beside: &[],
        keep_out: &[],
    };
    eaves.blocks(out, plan, &roof);
}

/// Where a porch roof rising over the main roof's eave ([`OverEave`])
/// meets the main roof: flashing over the line they meet along, a strip
/// on each slope, and, where its underside stands clear of the main
/// roof's top over the main roof's eave, a cheek in the wall's look at
/// each end, closing the wedge between the two roofs.
fn meet_main(out: &mut Vec<Block>, plan: &Plan, at: &Placed, over: &OverEave, metal: &Look) {
    let (l, side) = (at.length, at.side);
    let along = Vec3::new(at.along.x, 0.0, at.along.y);
    let out_from = Vec3::new(at.out.x, 0.0, at.out.y);
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let up_of = |slope: Vec3| {
        let up = along.cross(slope).normalize_or_zero();
        if up.y < 0.0 { -up } else { up }
    };
    let width = FLASHING / 2.0;
    // Up the main roof from the line, and down the porch's.
    let main_up = (Vec3::Y * over.main_rise - out_from).normalize_or_zero();
    let porch_down = (out_from * at.pitch.cos() - Vec3::Y * at.pitch.sin()).normalize_or_zero();
    let line = lift(at.at(l / 2.0, over.meet), over.main_at(over.meet));
    for (down, up) in [(main_up, up_of(main_up)), (porch_down, up_of(porch_down))] {
        out.push(oriented(
            "Flashing",
            line + down * (width / 2.0) + up * 0.02,
            (along, up),
            Vec3::new(l + 2.0 * side, 0.04, width),
            metal,
        ));
    }
    // The wedge between its underside and the main roof's top, from
    // where they meet out to the main roof's eaves' edge.
    let rise = over.main_rise - at.pitch.tan();
    let meets_under = over.meet + (thickness(at.shape) / at.pitch.cos()) / rise;
    if meets_under > over.edge - 0.05 {
        return;
    }
    let wall = super::gables::gable_look(plan, (at.at(0.0, -at.face), at.at(l, -at.face)));
    for u in [-side + PEDIMENT / 2.0, l + side - PEDIMENT / 2.0] {
        let [a, b, c] = [
            lift(at.at(u, meets_under), over.main_at(meets_under)),
            lift(at.at(u, over.edge), over.main_at(over.edge)),
            lift(at.at(u, over.edge), at.underside(over.edge)),
        ];
        for (center, rotation, size) in triangle_wedges(a, b, c, PEDIMENT) {
            out.push(Block {
                name: "Cheek",
                center,
                rotation,
                size,
                look: as_wedge(&wall),
            });
        }
    }
}
