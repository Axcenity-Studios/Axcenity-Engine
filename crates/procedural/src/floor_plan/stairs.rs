//! What a PlanStair makes (world building stage 3), and the holes stairs
//! cut in floors and ceilings.
//!
//! Stairs climb `Rise` (by default to the floor of the level above: the
//! plan's `WallHeight` and `FloorThickness`) in risers all the same
//! height, none taller than `StepHeight`. The last riser reaches the floor
//! above, so there's one tread fewer than risers. Straight, L and U
//! stairs are solid steps standing on the floor; L and U ones climb half
//! way to a landing and turn there (a quarter or half turn, `Turn` Left
//! or Right as seen walking up them). A spiral winds once round a post at
//! `Start`, its treads reaching out to `End`.
//!
//! **Runs of flights.** Straight stairs whose foot is where another's top
//! is ([`JOIN`]) carry on from it: they're one staircase through those
//! points, with a landing at each point between two flights
//! ([`join_flights`]). The run climbs to the floor above, shared among
//! its flights by their length so every riser is the same height, except
//! that a flight with its own `Rise` climbs just that (and the rest share
//! what's left). Its landings are as deep as the stairs are wide, so a
//! flight's steps stop half that short of the point at each end it
//! shares, and a landing at a turn fills the corner. A flight given
//! nothing to climb is a level walkway.
//!
//! A level above is a FloorPlan inside this one: its floors leave a
//! stairwell over each of these stairs ([`Stair::well`]), and so do this
//! plan's ceilings. Floors and ceilings with a hole in them are cut into
//! convex pieces ([`holed_slab`]).

use super::railings::{self, Sides};
use super::stair_styles::{self, Build, FlightAt, StairStyle};
use super::undersides::{self, Span, Underside};
use super::*;

/// Units thick: a spiral's treads.
const TREAD: f32 = 0.3;
/// Units across: a spiral's post.
const POST: f32 = 0.6;
/// Units thick and deep: open stairs' stringers, the beams their treads
/// rest on.
const STRINGER: (f32, f32) = (0.3, 1.0);
/// Units thick: the nosing lip on a solid step, and an open step's
/// riser board.
const NOSING: f32 = 0.15;
const RISER_BOARD: f32 = 0.08;
/// Units thick: open stairs' landings.
const OPEN_LANDING: f32 = 0.5;
/// Units across: the posts open stairs' landings stand on.
const SUPPORT: f32 = 0.4;
/// The narrowest a spiral may be, in units from its post's middle.
const SMALLEST_SPIRAL: f32 = 1.5;
/// Units under the floor above that a run of flights needs a stairwell
/// over: its flights and landings lower than this below it go under the
/// floor above, with no hole over them.
pub const HEADROOM: f32 = 7.0;

/// The shape of a PlanStair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StairShape {
    Straight,
    /// A quarter turn at a landing half way up.
    L,
    /// A half turn at a landing half way up, the second flight running
    /// back beside the first.
    U,
    Spiral,
}

impl StairShape {
    pub const ALL: [StairShape; 4] = [
        StairShape::Straight,
        StairShape::L,
        StairShape::U,
        StairShape::Spiral,
    ];

    /// Its name, as `PlanStairShape` has it.
    pub fn name(self) -> &'static str {
        match self {
            StairShape::Straight => "Straight",
            StairShape::L => "L",
            StairShape::U => "U",
            StairShape::Spiral => "Spiral",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> StairShape {
        match value {
            Some(Value::EnumItem(item)) => StairShape::ALL
                .into_iter()
                .find(|shape| shape.name() == item.item)
                .unwrap_or(StairShape::Straight),
            _ => StairShape::Straight,
        }
    }
}

/// One PlanStair, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Stair {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    pub shape: StairShape,
    /// It turns left (seen walking up), or winds that way.
    pub turn_left: bool,
    pub width: f32,
    /// Units up its foot stands (stairs up from a platform), and units it
    /// climbs from there.
    pub base: f32,
    pub rise: f32,
    pub step_height: f32,
    /// `rise` is its own `Rise`, not the floor above.
    pub own_rise: bool,
    /// Which sides have a railing (see [`super::railings`]), and how high
    /// it is above the steps' front edges.
    pub railing: Sides,
    pub railing_height: f32,
    pub railing_style: railings::Style,
    /// Solid down to the floor; if not, open treads on stringers.
    pub solid: bool,
    /// Units each tread reaches out over the riser below it.
    pub nosing: f32,
    /// Open stairs have nothing between their treads; if not, riser
    /// boards.
    pub open_risers: bool,
    /// How deep the landing at its top is, along the way up, if another
    /// flight carries on from it; 0 is as deep as the wider one is wide.
    pub landing_depth: f32,
    /// A railing round its stairwell on the level above (see [`guards`]).
    pub well_railing: bool,
    /// A handrail on the wall beside each side with no railing.
    pub wall_handrail: bool,
    /// Its plan's walls (each end and thickness), for wall handrails.
    pub walls: Vec<(Vec2, Vec2, f32)>,
    /// Walked on as a smooth slope (an unseen `Ramp` over each flight),
    /// not step by step.
    pub smooth: bool,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
    /// Where straight stairs stand in their run of flights (see
    /// [`join_flights`]); alone, a run of one.
    pub flight: Flight,
    // Stair styles and undersides:
    /// How its treads, risers and sides are built.
    pub style: StairStyle,
    /// What's under it. `solid` is whether this is Solid.
    pub underside: Underside,
    /// Open stairs saved before Underside (Solid off, no Underside of
    /// their own): posts under their landings only, as they had.
    pub legacy_open: bool,
    /// Its risers' and sides' paint colours, and the material files
    /// they're drawn with instead, if any.
    pub riser_color: Color3,
    pub riser_variant: Option<String>,
    pub side_color: Color3,
    pub side_variant: Option<String>,
}

/// Where a straight flight stands in its run of flights.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flight {
    /// Units up its foot is: the top of the flight before it.
    pub base: f32,
    /// How many risers it has, each `riser` tall. The last one reaches
    /// the landing or the floor at its top; 0 is a level walkway.
    pub risers: u32,
    pub riser: f32,
    /// Units of its line the landings at its foot and top take.
    pub trim: (f32, f32),
    /// The landing at its top where the next flight leaves, on the plan
    /// (anticlockwise).
    pub landing: Option<Vec<Vec2>>,
    /// The edges of that landing no flight leaves from, each with whether
    /// it's on the left going up.
    pub landing_edges: Vec<(Vec2, Vec2, bool)>,
    /// The top of its whole run.
    pub goal: f32,
}

impl Flight {
    /// The top of its last riser.
    pub fn top(&self) -> f32 {
        self.base + self.risers as f32 * self.riser
    }
}

impl Stair {
    /// How many risers it has, each `rise / risers` tall.
    pub fn risers(&self) -> u32 {
        (self.rise / self.step_height).ceil().clamp(2.0, 400.0) as u32
    }

    /// The way up its first flight, and that flight's length.
    fn first_flight(&self) -> Option<(Vec2, f32)> {
        let run = self.end - self.start;
        let length = run.length();
        (length > 0.1).then(|| (run / length, length))
    }

    /// The way it turns at its landing, from going `d`.
    fn turn(&self, d: Vec2) -> Vec2 {
        turn_of(self.turn_left, d)
    }

    /// The treads of an L's or U's two flights: as many as there are
    /// risers less two (the landing and the last riser up to the floor).
    fn split(&self) -> (u32, u32) {
        let treads = self.risers() - 2;
        let first = treads / 2;
        (first, treads - first)
    }

    /// The rectangle its steps stand on, on the plan (anticlockwise):
    /// its line less the landings at its ends.
    fn run_outline(&self) -> Option<Vec<Vec2>> {
        let (d, _) = self.first_flight()?;
        let (from, to) = (
            self.start + d * self.flight.trim.0,
            self.end - d * self.flight.trim.1,
        );
        if (to - from).dot(d) < 0.01 {
            return None;
        }
        let side = d.perp() * self.width / 2.0;
        let mut corners = vec![from - side, to - side, to + side, from + side];
        if area(&corners) < 0.0 {
            corners.reverse();
        }
        Some(corners)
    }

    /// What it covers on the plan, as convex outlines (anticlockwise):
    /// for straight stairs their steps and the landing at their top.
    pub fn outlines(&self) -> Vec<Vec<Vec2>> {
        if self.shape != StairShape::Straight {
            return self.well().map(|well| well.to_vec()).into_iter().collect();
        }
        self.run_outline()
            .into_iter()
            .chain(self.flight.landing.clone())
            .collect()
    }

    /// The holes it needs in the floor above, on its plan (convex,
    /// anticlockwise): what it covers within [`HEADROOM`] of the top of
    /// its run, everything for anything but straight stairs.
    pub fn wells(&self) -> Vec<Vec<Vec2>> {
        if self.shape != StairShape::Straight {
            return self.outlines();
        }
        let near_top = |top: f32| top > self.flight.goal - HEADROOM;
        let f = &self.flight;
        let run = self.run_outline().filter(|_| near_top(f.top()));
        let landing = f.landing.clone().filter(|_| near_top(f.top()));
        run.into_iter().chain(landing).collect()
    }

    /// The hole it needs in the floor above, on its plan, corners
    /// anticlockwise: see [`well`].
    pub fn well(&self) -> Option<[Vec2; 4]> {
        well(
            self.shape,
            self.turn_left,
            (self.start, self.end),
            self.width,
        )
    }
}

/// A railing round a stairwell on the level above, on the plan of the
/// stairs: from `a` to `b`, the floor beyond it the `out` way (one unit
/// long).
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub a: Vec2,
    pub b: Vec2,
    pub out: Vec2,
    pub height: f32,
    pub style: railings::Style,
    pub material: Material,
    pub variant: Option<String>,
    pub color: Color3,
}

/// Where `stair` comes up onto the floor above, across its top step:
/// the end of its stairwell people walk off (`None` for a spiral, or a
/// flight another carries on from).
fn arrival(stair: &Stair) -> Option<(Vec2, Vec2)> {
    let (d, length) = stair.first_flight()?;
    let w = stair.width;
    let t = stair.turn(d);
    let (middle, across) = match stair.shape {
        StairShape::Straight => {
            let f = &stair.flight;
            if f.landing.is_some() || f.top() < f.goal - 1e-3 {
                return None;
            }
            (stair.end - d * f.trim.1, d.perp())
        }
        StairShape::L => (stair.end + d * w / 2.0 + t * (w / 2.0 + length), d),
        StairShape::U => (stair.end + t * w - d * length, d.perp()),
        StairShape::Spiral => return None,
    };
    let half = across * w / 2.0;
    Some((middle - half, middle + half))
}

/// The railings round `stairs`' stairwells (each stair's [`Stair::wells`]
/// with `well_railing` on), on their plan: along every edge of a well but
/// where another well goes on or the stairs arrive. A spiral's well has
/// none: it comes up anywhere round it.
pub fn guards(stairs: &[Stair]) -> Vec<Guard> {
    let wells: Vec<(usize, Vec<Vec2>)> = stairs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.well_railing && s.shape != StairShape::Spiral)
        .flat_map(|(i, s)| s.wells().into_iter().map(move |well| (i, well)))
        .collect();
    let edges = |well: &[Vec2]| {
        (0..well.len())
            .map(|k| (well[k], well[(k + 1) % well.len()]))
            .collect::<Vec<_>>()
    };
    let arrivals: Vec<(Vec2, Vec2)> = stairs.iter().filter_map(arrival).collect();
    let mut out = Vec::new();
    for (index, (owner, well)) in wells.iter().enumerate() {
        let stair = &stairs[*owner];
        let middle = well.iter().copied().sum::<Vec2>() / well.len() as f32;
        let covers: Vec<(Vec2, Vec2)> = wells
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != index)
            .flat_map(|(_, (_, other))| edges(other))
            .chain(arrivals.iter().copied())
            .collect();
        for (p, q) in edges(well) {
            let length = p.distance(q);
            if length < 0.3 {
                continue;
            }
            let u = (q - p) / length;
            let mut normal = u.perp();
            if normal.dot(middle - (p + q) / 2.0) > 0.0 {
                normal = -normal;
            }
            for (from, to) in uncovered(p, u, length, &covers) {
                if to - from >= 0.3 {
                    out.push(Guard {
                        a: p + u * from,
                        b: p + u * to,
                        out: normal,
                        height: stair.railing_height,
                        style: stair.railing_style,
                        material: stair.material,
                        variant: stair.variant.clone(),
                        color: stair.color,
                    });
                }
            }
        }
    }
    out
}

/// What of the line from `p` going `u` for `length` none of `covers`
/// lies along, as spans of units along it.
fn uncovered(p: Vec2, u: Vec2, length: f32, covers: &[(Vec2, Vec2)]) -> Vec<(f32, f32)> {
    let mut left = vec![(0.0, length)];
    for &(a, b) in covers {
        let off = |x: Vec2| (x - p).perp_dot(u).abs();
        if off(a) > 0.02 || off(b) > 0.02 {
            continue;
        }
        let (s, e) = ((a - p).dot(u), (b - p).dot(u));
        let (s, e) = (s.min(e), s.max(e));
        left = left
            .into_iter()
            .flat_map(|(from, to): (f32, f32)| {
                [(from, to.min(s)), (from.max(e), to)]
                    .into_iter()
                    .filter(|(x, y)| y - x > 1e-3)
            })
            .collect();
    }
    left
}

/// The way stairs going `d` turn at their landing.
fn turn_of(turn_left: bool, d: Vec2) -> Vec2 {
    // With Y down on the plan (as the editor shows it), a turn to the
    // left is towards `-perp`.
    if turn_left { -d.perp() } else { d.perp() }
}

/// The hole stairs of `shape` from `start` (to `end`, `width` wide) need
/// in the floor above, on their plan, corners anticlockwise: over the
/// whole of straight, U and spiral stairs, and over an L's landing and
/// upper flight. `None` if they're too short to be stairs.
pub fn well(
    shape: StairShape,
    turn_left: bool,
    (start, end): (Vec2, Vec2),
    w: f32,
) -> Option<[Vec2; 4]> {
    let run = end - start;
    let length = run.length();
    if length <= 0.1 {
        return None;
    }
    let d = run / length;
    let t = turn_of(turn_left, d);
    let (frame, x, z) = match shape {
        StairShape::Straight => (
            Frame {
                origin: start,
                x: d,
                z: d.perp(),
            },
            (0.0, length),
            (-w / 2.0, w / 2.0),
        ),
        StairShape::L => (
            Frame {
                origin: end,
                x: d,
                z: t,
            },
            (0.0, w),
            (-w / 2.0, w / 2.0 + length),
        ),
        StairShape::U => (
            Frame {
                origin: end,
                x: d,
                z: t,
            },
            (-length, w),
            (-w / 2.0, w * 1.5),
        ),
        StairShape::Spiral => {
            let reach = length.max(SMALLEST_SPIRAL);
            (
                Frame {
                    origin: start,
                    x: Vec2::X,
                    z: Vec2::Y,
                },
                (-reach, reach),
                (-reach, reach),
            )
        }
    };
    let at = |a: f32, b: f32| frame.origin + frame.x * a + frame.z * b;
    let mut corners = [at(x.0, z.0), at(x.1, z.0), at(x.1, z.1), at(x.0, z.1)];
    if area(&corners) < 0.0 {
        corners.reverse();
    }
    Some(corners)
}

/// Steps for a flight from `from` going `d` for `length`, `width` wide:
/// `treads` of them, the first one's top a riser above `lift`, built in
/// the stair's style (see [`stair_styles`]); with a smooth ramp to walk
/// on if `smooth`. Basic stairs are solid down to the floor, or open:
/// treads on a stringer each side.
#[allow(clippy::too_many_arguments)]
fn flight(
    out: &mut Vec<Block>,
    from: Vec2,
    d: Vec2,
    length: f32,
    width: f32,
    (treads, lift): (u32, f32),
    riser: f32,
    (build, smooth): (&Build, bool),
) {
    if treads == 0 {
        return;
    }
    if smooth {
        out.extend(ramp(from, d, length, width, (treads, lift, riser)));
    }
    if build.style != StairStyle::Basic {
        let at = FlightAt {
            from,
            d,
            length,
            width,
            treads,
            lift,
            riser,
            ground: lift.min(0.0),
        };
        stair_styles::flight(out, &at, build);
        return;
    }
    let look = &build.looks.tread;
    let details = build;
    let solid = build.solid();
    let frame = Frame {
        origin: from,
        x: d,
        z: d.perp(),
    };
    let going = length / treads as f32;
    for k in 0..treads {
        let top = lift + (k + 1) as f32 * riser;
        // Solid down to the floor, or to the ground a foot below it
        // stands on.
        let bottom = if solid { lift.min(0.0) } else { top - TREAD };
        let front = going * k as f32;
        // An open tread reaches out over the riser itself; a solid step
        // has a lip there.
        let reach = if solid { 0.0 } else { details.nosing };
        out.extend(frame.block(
            "Step",
            (front - reach, going * (k + 1) as f32),
            (bottom, top),
            (-width / 2.0, width / 2.0),
            look,
        ));
        if solid && details.nosing > 0.0 {
            out.extend(frame.block(
                "Nosing",
                (front - details.nosing, front),
                ((top - NOSING).max(bottom), top),
                (-width / 2.0, width / 2.0),
                look,
            ));
        }
        if !solid && !details.open_risers {
            // Under this tread's front, down to the one below.
            let below = (lift + k as f32 * riser).max(0.0);
            if top - TREAD > below + 0.01 {
                out.extend(frame.block(
                    "Riser",
                    (front, front + RISER_BOARD),
                    (below, top - TREAD),
                    (-width / 2.0, width / 2.0),
                    look,
                ));
            }
        }
    }
    if solid {
        return;
    }
    // Under the treads' front edges, the line they climb along.
    let (across, deep) = STRINGER;
    let under = |x: f32| lift + riser + x * riser / going - TREAD - deep / 2.0;
    for side in [-1.0, 1.0] {
        let at = |x: f32| {
            let p = from + d * x + d.perp() * side * (width / 2.0 - across / 2.0);
            Vec3::new(p.x, under(x), p.y)
        };
        out.extend(railings::beam(
            "Stringer",
            at(0.0),
            at(length),
            (across, deep),
            look,
        ));
    }
    // Posts under the stringers, picked as Supports (open stairs from
    // before had only their landings' posts).
    if build.underside == Underside::Supports && !build.legacy_open {
        let bottom = |x: f32| under(x) - deep / 2.0;
        let span = Span {
            from,
            to: from + d * length,
            width,
            under: (bottom(0.0).max(0.0), bottom(length)),
            ground: lift.min(0.0),
        };
        undersides::supports(out, &span, &build.kit);
    }
}

/// Units thick: a flight's unseen ramp; the steepest one, in degrees.
const RAMP: f32 = 0.2;
const STEEPEST_RAMP: f32 = 44.0;

/// The names of the parts a flight with a smooth ramp is walked on by
/// instead: these don't collide (see `ramp`).
pub fn under_ramp(name: &str) -> bool {
    matches!(
        name,
        "Step"
            | "Nosing"
            | "Riser"
            | "Stringer"
            // Stair styles:
            | "Board"
            | "Bar"
            | "Rod"
            | "Carrier"
            | "Skirt"
            | "Flange"
            | "Core"
            | "Spine"
            | "Bracket"
    )
}

/// An unseen slab along a flight's steps' front edges, from a going in
/// front of its foot (on what it stands on) to its top, that it's walked
/// on by: up and down in one smooth slope, not a bump at each step.
fn ramp(
    from: Vec2,
    d: Vec2,
    length: f32,
    width: f32,
    (treads, lift, riser): (u32, f32, f32),
) -> Option<Block> {
    let going = length / treads as f32;
    // Steeper than a character walks up (a controller's MaxSlopeAngle is
    // 45° unless set): its steps are climbed one by one instead.
    if riser > going * STEEPEST_RAMP.to_radians().tan() {
        return None;
    }
    let top = lift + (treads + 1) as f32 * riser;
    // Its top face through the front edges: down a half thickness,
    // measured square to the slope.
    let down = RAMP / 2.0 * (1.0 + (riser / going).powi(2)).sqrt();
    let at = |x: f32, y: f32| {
        let p = from + d * x;
        Vec3::new(p.x, y - down, p.y)
    };
    let unseen = part(Material::SmoothPlastic, Color3::new(1.0, 1.0, 1.0), 1.0);
    railings::beam(
        "Ramp",
        at(-going, lift),
        at(length, top),
        (width, RAMP),
        &unseen,
    )
}

/// A landing over `outline` with its top at `top`, in the stair's style
/// (see [`stair_styles::landing`]). A Basic one is solid down to the
/// floor, or a slab on a post at each corner (as Supports).
fn landing_slab(out: &mut Vec<Block>, outline: &[Vec2], top: f32, build: &Build) {
    if build.style != StairStyle::Basic {
        stair_styles::landing(out, outline, (0.0, top), build);
        return;
    }
    let look = &build.looks.tread;
    if build.solid() {
        out.extend(slab_blocks(
            "Landing",
            outline,
            0.0,
            top,
            is_rectangle(outline),
            look,
        ));
        return;
    }
    let thick = OPEN_LANDING.min(top);
    out.extend(slab_blocks(
        "Landing",
        outline,
        top - thick,
        thick,
        is_rectangle(outline),
        look,
    ));
    // A post at each corner (`SUPPORT` across), or none for Open.
    debug_assert_eq!(build.kit.kind.post(), SUPPORT);
    undersides::landing(
        out,
        outline,
        (0.0, top - thick),
        build.underside,
        &build.kit,
    );
}

/// What `stair` makes, on the plan.
pub fn stair_blocks(stair: &Stair) -> Vec<Block> {
    let Some((d, length)) = stair.first_flight() else {
        return Vec::new();
    };
    let look = part(stair.material, stair.color, 0.0).with_variant(stair.variant.as_deref());
    let build = Build::of(stair);
    let build = (&build, stair.smooth);
    let mut railing = Vec::new();
    let mut rails = railings::Rails::new(&mut railing, &look, stair.railing_height);
    rails.style = stair.railing_style;
    let risers = stair.risers();
    let riser = stair.rise / risers as f32;
    let w = stair.width;
    let mut out = Vec::new();
    match stair.shape {
        StairShape::Straight => {
            let f = &stair.flight;
            rails.climb = f.riser;
            let from = stair.start + d * f.trim.0;
            let run = length - f.trim.0 - f.trim.1;
            if f.risers >= 2 {
                flight(
                    &mut out,
                    from,
                    d,
                    run,
                    w,
                    (f.risers - 1, f.base),
                    f.riser,
                    build,
                );
            } else if f.base > 0.0 && run > 0.01 {
                // Nothing to climb but its last riser, if that: a level
                // walkway at its foot's height.
                let side = d.perp() * w / 2.0;
                let to = from + d * run;
                let mut walk = vec![from - side, to - side, to + side, from + side];
                if area(&walk) < 0.0 {
                    walk.reverse();
                }
                landing_slab(&mut out, &walk, f.base, build.0);
            }
            railings::straight(&mut rails, stair, f, (from, d, run));
            if let Some(landing) = &f.landing {
                landing_slab(&mut out, landing, f.top(), build.0);
            }
        }
        StairShape::L | StairShape::U => {
            let (first, second) = stair.split();
            let t = stair.turn(d);
            rails.climb = riser;
            flight(
                &mut out,
                stair.start,
                d,
                length,
                w,
                (first, 0.0),
                riser,
                build,
            );
            let landing = Frame {
                origin: stair.end,
                x: d,
                z: t,
            };
            let top = (first + 1) as f32 * riser;
            let (across, from, way) = if stair.shape == StairShape::L {
                (
                    (-w / 2.0, w / 2.0),
                    stair.end + d * w / 2.0 + t * w / 2.0,
                    t,
                )
            } else {
                ((-w / 2.0, w * 1.5), stair.end + t * w, -d)
            };
            // The landing's outline, and its open edges, on the side away
            // from the turn.
            let at = |x: f32, z: f32| landing.origin + landing.x * x + landing.z * z;
            let mut outline = vec![
                at(0.0, across.0),
                at(w, across.0),
                at(w, across.1),
                at(0.0, across.1),
            ];
            if area(&outline) < 0.0 {
                outline.reverse();
            }
            landing_slab(&mut out, &outline, top, build.0);
            railings::turning_flight(
                &mut rails,
                stair,
                (stair.start, d, length),
                (first, 0.0, riser),
                (true, true),
            );
            railings::turning_flight(
                &mut rails,
                stair,
                (from, way, length),
                (second, top, riser),
                (true, true),
            );
            let outside = !stair.turn_left;
            let mut open = vec![
                (at(w, across.0), at(w, across.1), outside),
                (at(0.0, across.0), at(w, across.0), outside),
            ];
            if stair.shape == StairShape::U {
                open.push((at(0.0, across.1), at(w, across.1), outside));
            }
            rails.round_landing(&outline, &open, top, stair.railing);
            flight(
                &mut out,
                from,
                way,
                length,
                w,
                (second, (first + 1) as f32 * riser),
                riser,
                build,
            );
        }
        StairShape::Spiral => {
            let reach = length.max(SMALLEST_SPIRAL);
            let treads = risers - 1;
            let step = std::f32::consts::TAU / risers as f32;
            // A left turn seen from above with Y down is clockwise with
            // Y up, the way angles run.
            let sign = if stair.turn_left { -1.0 } else { 1.0 };
            let first = d.y.atan2(d.x);
            let half = (reach * (step / 2.0).tan() * 1.05).min(reach);
            let mut ends = Vec::new();
            for k in 0..treads {
                let angle = first + sign * step * (k as f32 + 0.5);
                let out_from_post = Vec2::new(angle.cos(), angle.sin());
                let frame = Frame {
                    origin: stair.start,
                    x: out_from_post,
                    z: out_from_post.perp(),
                };
                let top = (k + 1) as f32 * riser;
                ends.push((
                    stair.start + out_from_post * (reach - railings::SPIRAL_INSET),
                    top,
                ));
                out.extend(frame.block(
                    "Step",
                    (POST / 2.0, reach),
                    ((top - TREAD).max(0.0), top),
                    (-half, half),
                    &look,
                ));
            }
            let post = Frame {
                origin: stair.start,
                x: Vec2::X,
                z: Vec2::Y,
            };
            out.extend(post.block(
                "Post",
                (-POST / 2.0, POST / 2.0),
                (0.0, stair.rise),
                (-POST / 2.0, POST / 2.0),
                &look,
            ));
            railings::spiral(&mut rails, stair, &ends);
        }
    }
    // Its handrails go in as it's dropped.
    drop(rails);
    out.append(&mut railing);
    // Turning and spiral stairs are made from the floor, then stood on
    // their base; straight flights climb from theirs (`Flight::base`).
    if stair.shape != StairShape::Straight && stair.base != 0.0 {
        for block in &mut out {
            block.center.y += stair.base;
        }
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// Works out each straight flight's place in its run of flights (see the
/// module's notes): which flights carry on from which, how high each
/// climbs and the landings between them. `floor_above` is what a run
/// climbs to unless its flights say otherwise.
pub(super) fn join_flights(stairs: &mut [Stair], floor_above: f32) {
    let n = stairs.len();
    let straight: Vec<bool> = stairs
        .iter()
        .map(|s| s.shape == StairShape::Straight && s.first_flight().is_some())
        .collect();
    // The flight that carries on from each one's top, the first in tree
    // order, and the one before each.
    let mut next = vec![None; n];
    let mut before = vec![None; n];
    for i in (0..n).filter(|&i| straight[i]) {
        next[i] = (0..n).find(|&j| {
            j != i
                && straight[j]
                && before[j].is_none()
                && stairs[i].end.distance(stairs[j].start) <= JOIN
        });
        if let Some(j) = next[i] {
            before[j] = Some(i);
        }
    }
    let mut done = vec![false; n];
    // Runs from their first flight, then any loop of flights from its
    // first in tree order.
    let firsts: Vec<usize> = (0..n)
        .filter(|&i| straight[i] && before[i].is_none())
        .chain((0..n).filter(|&i| straight[i]))
        .collect();
    for first in firsts {
        if done[first] {
            continue;
        }
        let mut run = vec![first];
        done[first] = true;
        while let Some(j) = next[*run.last().unwrap()].filter(|&j| !done[j]) {
            done[j] = true;
            run.push(j);
        }
        place_run(stairs, &run, floor_above);
    }
}

/// Sets each flight's [`Flight`] in `run` (flights in order up).
fn place_run(stairs: &mut [Stair], run: &[usize], floor_above: f32) {
    if let [only] = run {
        let stair = &mut stairs[*only];
        let risers = stair.risers();
        stair.flight = Flight {
            base: stair.base,
            risers,
            riser: stair.rise / risers as f32,
            goal: stair.base + stair.rise,
            ..Flight::default()
        };
        return;
    }
    let mut flights = vec![Flight::default(); run.len()];
    // The landings between flights, and the ends of their lines they
    // take.
    for k in 0..run.len() - 1 {
        let (a, b) = (&stairs[run[k]], &stairs[run[k + 1]]);
        let depth = if a.landing_depth > 0.0 {
            a.landing_depth / 2.0
        } else {
            a.width.max(b.width) / 2.0
        };
        flights[k].trim.1 = depth;
        flights[k + 1].trim.0 = depth;
        if let Some((outline, open)) = landing(a, b, depth) {
            flights[k].landing = Some(outline);
            flights[k].landing_edges = open;
        }
    }
    let lengths: Vec<f32> = run
        .iter()
        .zip(&flights)
        .map(|(&i, f)| {
            let length = stairs[i].first_flight().map_or(0.0, |(_, l)| l);
            (length - f.trim.0 - f.trim.1).max(0.0)
        })
        .collect();
    // Flights with their own Rise climb it; the rest share what's left
    // of the way to the floor above by their length, all with risers the
    // same height.
    let own: f32 = run
        .iter()
        .filter(|&&i| stairs[i].own_rise)
        .map(|&i| stairs[i].rise)
        .sum();
    let shared: Vec<usize> = (0..run.len())
        .filter(|&k| !stairs[run[k]].own_rise)
        .collect();
    // From the first flight's foot.
    let foot = stairs[run[0]].base;
    let left = (floor_above - foot - own).max(0.0);
    let shared_length: f32 = shared.iter().map(|&k| lengths[k]).sum();
    for (k, f) in flights.iter_mut().enumerate() {
        let stair = &stairs[run[k]];
        if stair.own_rise {
            f.risers = (stair.rise / stair.step_height).ceil().clamp(1.0, 400.0) as u32;
            f.riser = stair.rise / f.risers as f32;
        }
    }
    if left > 0.0 && shared_length > 0.01 {
        let step = shared
            .iter()
            .map(|&k| stairs[run[k]].step_height)
            .fold(f32::INFINITY, f32::min);
        let risers = (left / step).ceil().clamp(1.0, 400.0) as u32;
        let riser = left / risers as f32;
        // Largest remainders, so they add up to `risers`.
        let mut given = 0;
        let mut rest: Vec<(f32, usize)> = Vec::new();
        for &k in &shared {
            let wanted = risers as f32 * lengths[k] / shared_length;
            flights[k].risers = wanted.floor() as u32;
            flights[k].riser = riser;
            given += flights[k].risers;
            rest.push((wanted.fract(), k));
        }
        rest.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, k) in rest.into_iter().take((risers - given) as usize) {
            flights[k].risers += 1;
        }
    }
    let mut base = foot;
    for f in &mut flights {
        f.base = base;
        base = f.top();
    }
    for (&i, mut f) in run.iter().zip(flights) {
        f.goal = base;
        stairs[i].flight = f;
    }
}

/// The landing where `b` leaves from `a`'s top, `depth` each way from
/// the point they share: the ends of the two flights' steps and, at a
/// turn, the corner between their sides (if it's near). With it, its
/// edges neither flight leaves from, each with whether it's on the left
/// going up.
type Landing = (Vec<Vec2>, Vec<(Vec2, Vec2, bool)>);

fn landing(a: &Stair, b: &Stair, depth: f32) -> Option<Landing> {
    let ((da, _), (db, _)) = (a.first_flight()?, b.first_flight()?);
    let at = a.end;
    let mut points = Vec::new();
    for side in [-1.0, 1.0] {
        let (na, nb) = (
            da.perp() * side * a.width / 2.0,
            db.perp() * side * b.width / 2.0,
        );
        points.push(at - da * depth + na);
        points.push(at + db * depth + nb);
        // Where the two sides' lines cross, filling the outside of a
        // turn.
        let cross = da.perp_dot(db);
        if cross.abs() > 0.05 {
            let t = (at + nb - (at + na)).perp_dot(db) / cross;
            let corner = at + na + da * t;
            if corner.distance(at) <= depth * 2.2 {
                points.push(corner);
            }
        }
    }
    let hull = convex_hull(points);
    if hull.len() < 3 || area(&hull).abs() <= 1e-3 {
        return None;
    }
    // The edges the flights' ends lie along.
    let edge = |d: Vec2, n: Vec2, middle: Vec2| (d, n, middle);
    let ends = [
        edge(da, da.perp() * a.width / 2.0, at - da * depth),
        edge(db, db.perp() * b.width / 2.0, at + db * depth),
    ];
    let on_end = |p: Vec2, q: Vec2| {
        ends.iter().any(|&(d, n, middle)| {
            [p, q].iter().all(|&x| {
                (x - middle).dot(d).abs() < 1e-3
                    && (x - middle).dot(n.normalize_or_zero()).abs() <= n.length() + 1e-3
            })
        })
    };
    let (left_a, left_b) = (-da.perp(), -db.perp());
    let open = (0..hull.len())
        .map(|i| (hull[i], hull[(i + 1) % hull.len()]))
        .filter(|&(p, q)| !on_end(p, q))
        .map(|(p, q)| {
            let middle = (p + q) / 2.0 - at;
            (p, q, middle.dot(left_a) + middle.dot(left_b) > 0.0)
        })
        .collect();
    Some((hull, open))
}

/// The convex hull of `points`, anticlockwise (as [`area`] counts it).
fn convex_hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-4);
    if points.len() < 3 {
        return points;
    }
    let turn = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::new();
    for pass in [false, true] {
        let start = hull.len();
        let ordered: Vec<Vec2> = if pass {
            points.iter().rev().copied().collect()
        } else {
            points.clone()
        };
        for p in ordered {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-6
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    if area(&hull) < 0.0 {
        hull.reverse();
    }
    hull
}

/// The part of the convex polygon `piece` to the left of `a` to `b`
/// (seen with Y up).
fn clip(piece: &[Vec2], a: Vec2, b: Vec2) -> Vec<Vec2> {
    let side = |p: Vec2| (b - a).perp_dot(p - a);
    let mut out = Vec::new();
    for i in 0..piece.len() {
        let (p, q) = (piece[i], piece[(i + 1) % piece.len()]);
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// The convex `piece` with the convex `hole` (both anticlockwise) taken
/// out, as convex pieces.
pub(super) fn subtract(piece: Vec<Vec2>, hole: &[Vec2]) -> Vec<Vec<Vec2>> {
    let mut inside = piece;
    let mut out = Vec::new();
    for i in 0..hole.len() {
        let (a, b) = (hole[i], hole[(i + 1) % hole.len()]);
        let outer = clip(&inside, b, a);
        if outer.len() >= 3 && area(&outer).abs() > 1e-4 {
            out.push(outer);
        }
        inside = clip(&inside, a, b);
        if inside.len() < 3 {
            break;
        }
    }
    out
}

/// A slab over `outline` (anticlockwise) from `bottom`, `thickness`
/// thick, with `holes` (stairwells) left out.
pub(super) fn holed_slab(
    name: &'static str,
    outline: &[Vec2],
    (bottom, thickness): (f32, f32),
    holes: &[Vec<Vec2>],
    look: &Look,
) -> Vec<Block> {
    let (low, high) = outline.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), p| (low.min(*p), high.max(*p)),
    );
    let holes: Vec<&Vec<Vec2>> = holes
        .iter()
        .filter(|hole| {
            hole.iter().any(|p| p.x > low.x)
                && hole.iter().any(|p| p.x < high.x)
                && hole.iter().any(|p| p.y > low.y)
                && hole.iter().any(|p| p.y < high.y)
        })
        .collect();
    if holes.is_empty() {
        return slab_blocks(
            name,
            outline,
            bottom,
            thickness,
            is_rectangle(outline),
            look,
        );
    }
    let mut pieces: Vec<Vec<Vec2>> = triangulate(outline)
        .into_iter()
        .map(|triangle| triangle.to_vec())
        .collect();
    for hole in holes {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| subtract(piece, hole))
            .collect();
    }
    let wedge = as_wedge(look);
    let lift = |p: Vec2| Vec3::new(p.x, bottom + thickness / 2.0, p.y);
    let mut out = Vec::new();
    for piece in pieces {
        for i in 1..piece.len() - 1 {
            let (a, b, c) = (piece[0], piece[i], piece[i + 1]);
            if (b - a).perp_dot(c - a).abs() < 1e-4 {
                continue;
            }
            for (center, rotation, size) in triangle_wedges(lift(a), lift(b), lift(c), thickness) {
                out.push(Block {
                    name,
                    center,
                    rotation,
                    size,
                    look: wedge.clone(),
                });
            }
        }
    }
    out
}

// Stair handles and railings at creation:

/// What a straight flight drawn now from `start` to `end` would climb:
/// carrying on from a flight whose top is at `start` (its look and step
/// height, and the run's climb shared), else on its own from `base`
/// with risers no taller than `step_height`, as the Stairs tool's new
/// stairs are. For the Stairs tool's ghost: how many steps, how tall and
/// how deep.
pub fn draw_stair_on(plan: &Plan, start: Vec2, end: Vec2, base: f32, step_height: f32) -> Drawn {
    let floor_above = plan.settings.wall_height + plan.settings.floor_thickness;
    let mut stairs = plan.stairs.clone();
    let before = stairs
        .iter()
        .find(|s| s.shape == StairShape::Straight && s.end.distance(start) <= JOIN);
    let mut new = match before {
        Some(before) => before.clone(),
        None => {
            let Some(any) = stairs.first() else {
                return Drawn::alone(start, end, base, step_height, floor_above);
            };
            let mut new = any.clone();
            new.base = base;
            new.step_height = step_height;
            new.landing_depth = 0.0;
            new
        }
    };
    new.start = start;
    new.end = end;
    new.shape = StairShape::Straight;
    new.own_rise = false;
    new.rise = (floor_above - new.base).max(0.5);
    stairs.push(new);
    join_flights(&mut stairs, floor_above);
    let new = &stairs[stairs.len() - 1];
    let f = &new.flight;
    let run = (start.distance(end) - f.trim.0 - f.trim.1).max(0.0);
    Drawn {
        risers: f.risers,
        riser: f.riser,
        tread: (f.risers >= 2).then(|| run / (f.risers - 1) as f32),
        base: f.base,
    }
}

/// A flight [`draw_stair_on`] would draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// How many risers it climbs, each `riser` tall, from `base`.
    pub risers: u32,
    pub riser: f32,
    /// Each tread's depth (its going), if it has steps.
    pub tread: Option<f32>,
    pub base: f32,
}

impl Drawn {
    /// A flight on a plan with no stairs yet: from `base` to the floor
    /// above in risers no taller than `step_height`.
    fn alone(start: Vec2, end: Vec2, base: f32, step_height: f32, floor_above: f32) -> Drawn {
        let rise = (floor_above - base).max(0.5);
        let risers = (rise / step_height.max(0.1)).ceil().clamp(2.0, 400.0) as u32;
        Drawn {
            risers,
            riser: rise / risers as f32,
            tread: Some(start.distance(end) / (risers - 1) as f32),
            base,
        }
    }
}
