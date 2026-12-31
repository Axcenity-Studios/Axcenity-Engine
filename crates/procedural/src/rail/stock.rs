//! Rolling stock (trains stage R8): the cars a train is made of, at their
//! real sizes, each in its own space (metres made units: X along the car
//! towards its front, Y up from the rails' tops, Z across, its origin on
//! the rails under its middle).
//!
//! The first is a two-car regional diesel unit shaped after the British
//! Rail Class 158 (shape only: no operator's colours or marks). Each car's
//! body is 22.2 m long, 2.7 m wide at its waist and 3.81 m tall over the
//! rails; its sides stand upright to the waist and lean in above it
//! (tumblehome) to a curved roof; its floor 1.1 m up on two bogies 16 m
//! apart, each with two wheelsets 2.6 m apart on 840 mm wheels. Its cab
//! end leans back 10 degrees above the waist and every edge of it is
//! rounded over 0.3 m; its other end is flat for the gangway to the next
//! car.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use crate::street_kit::{Fixture, Part, m, shapes};

mod bogies;
mod cab;
mod interior;
mod layers;
mod looks;
pub mod metro;
pub use layers::{INSIDE_DRAWN_WITHIN, Layer, NEAR_DRAWN_WITHIN, left_out_from, thin_far};
mod roof_gear;
mod running_gear;
mod seats;
pub use seats::{Detail as SeatDetail, Place as SeatPlace, Which as SeatWhich};
mod trim;
mod walls;

/// Which kind of car a train is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stock {
    /// The regional diesel unit ([`regional_car`]).
    #[default]
    Regional,
    /// The metro car ([`metro::metro_car`]).
    Metro,
}

/// What a running train needs to know of its cars' sizes, metres: each
/// body's length, the spacing of coupled cars, its bogies' middles either
/// side of its own, each bogie's wheelsets either side of its middle,
/// half a body's width, its
/// doorways' middles along it, half a doorway's width, half a leaf's,
/// the doorways' heads, how far out a doorway's step (or its sill)
/// reaches, and how far out a leaf first moves before it slides (into
/// the wall when less than none).
pub struct Sizes {
    pub length: f64,
    pub spacing: f64,
    pub bogie_centres: f64,
    pub wheelsets: f64,
    pub half_width: f64,
    pub doorways: &'static [f64],
    pub door_half: f64,
    pub leaf_half: f64,
    pub door_top: f64,
    pub step_out: f64,
    pub leaf_out: f64,
}

/// A bend too tight for a stock's trains to look right on
/// ([`Stock::bend_fit`]): they run round it, but their long cars swing
/// across the track.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BendFit {
    /// The bend's radius, metres.
    pub radius_m: f64,
    /// The radius (metres) from which the trains look right.
    pub looks_right_from_m: f64,
    /// Whether two coupled cars' inner corners touch on it.
    pub cars_touch: bool,
}

impl Stock {
    /// The stock a Train's `Stock` setting names; anything else is the
    /// regional unit.
    pub fn named(item: &str) -> Stock {
        match item {
            "Metro" => Stock::Metro,
            _ => Stock::Regional,
        }
    }

    pub fn sizes(self) -> Sizes {
        match self {
            Stock::Regional => Sizes {
                length: BODY_LENGTH,
                spacing: CAR_SPACING,
                bogie_centres: BOGIE_CENTRES,
                wheelsets: WHEELBASE,
                half_width: HALF_WIDTH,
                doorways: &DOORWAYS,
                door_half: DOOR_HALF,
                leaf_half: LEAF_HALF,
                door_top: DOOR_TOP,
                step_out: STEP_OUT,
                leaf_out: 0.06,
            },
            Stock::Metro => Sizes {
                length: metro::LENGTH,
                spacing: metro::SPACING,
                bogie_centres: metro::BOGIE_CENTRES,
                wheelsets: metro::WHEELBASE,
                half_width: metro::HALF_WIDTH,
                doorways: &metro::DOORWAYS,
                door_half: metro::DOOR_HALF,
                leaf_half: metro::DOOR_HALF / 2.0,
                door_top: metro::DOOR_TOP,
                step_out: metro::HALF_WIDTH,
                leaf_out: -0.035,
            },
        }
    }

    /// The tightest curve (its radius, metres) this stock's trains look
    /// right on: as tight as real cars this long are laid out for (about
    /// 90 m for a regional unit's 22 m cars, 70 m for a metro's in its
    /// yards). Tighter still they run, but their bodies cut far across
    /// the track, and below about 34 m (regional) or 50 m (metro) two
    /// coupled cars' inner corners meet ([`Stock::ends_gap_on_curve`]).
    pub fn tightest_curve(self) -> f64 {
        match self {
            Stock::Regional => 90.0,
            Stock::Metro => 70.0,
        }
    }

    /// How far apart (metres) two coupled cars' ends are at their inner
    /// corners on a curve `radius` metres round, each car's body on the
    /// line between its bogies as a running train's is (less than none:
    /// they cut into each other). On the straight it's the gap between
    /// coupled cars' bodies.
    pub fn ends_gap_on_curve(self, radius: f64) -> f64 {
        let sizes = self.sizes();
        let (half, width) = (sizes.length / 2.0, sizes.half_width);
        let on = |s: f64| {
            let a = s / radius;
            glam::DVec2::new(radius * a.sin(), radius - radius * a.cos())
        };
        // Each car's middle and the way along it: the line between its
        // bogies, the cars' middles a spacing apart along the track.
        let car = |middle: f64| {
            let (front, back) = (
                on(middle + sizes.bogie_centres),
                on(middle - sizes.bogie_centres),
            );
            ((front + back) / 2.0, (front - back).normalize())
        };
        let cars = [car(-sizes.spacing / 2.0), car(sizes.spacing / 2.0)];
        let corners = |(middle, way): (glam::DVec2, glam::DVec2), end: f64| {
            let across = way.perp();
            [-1.0, 1.0].map(|s| middle + way * (end * half) + across * (s * width))
        };
        // How far past its own end each car's axis reaches the other's
        // nearest corner.
        let gap = |(middle, way): (glam::DVec2, glam::DVec2), end: f64, other: [glam::DVec2; 2]| {
            other
                .iter()
                .map(|&p| end * (p - middle).dot(way) - half)
                .fold(f64::MAX, f64::min)
        };
        gap(cars[0], 1.0, corners(cars[1], -1.0)).min(gap(cars[1], -1.0, corners(cars[0], 1.0)))
    }

    /// How this stock's trains fit a bend `radius` metres round, for the
    /// track tool's note: `None` where they look right on it.
    pub fn bend_fit(self, radius: f64) -> Option<BendFit> {
        (radius < self.tightest_curve()).then(|| BendFit {
            radius_m: radius,
            looks_right_from_m: self.tightest_curve(),
            cars_touch: self.ends_gap_on_curve(radius) <= 0.0,
        })
    }

    /// A car, with its cab at its front when `cab`.
    pub fn car(self, cab: bool) -> Fixture {
        match self {
            Stock::Regional => regional_car(cab),
            Stock::Metro => metro::metro_car(cab, false),
        }
    }

    /// One of a car's bogies (see [`Layer::Bogie`]), its middle at X 0 and
    /// its outer end toward +X, with lifeguards before its outer wheels
    /// when `guarded` (a regional cab's leading bogie): the rails' top
    /// under its middle at Y 0, as under a car's.
    pub fn bogie(self, guarded: bool) -> Fixture {
        let parts = match self {
            Stock::Regional => bogies::bogie(BOGIE_CENTRES, WHEELBASE, WHEEL, guarded),
            Stock::Metro => {
                bogies::bogie(metro::BOGIE_CENTRES, metro::WHEELBASE, metro::WHEEL, false)
            }
        };
        Fixture {
            parts,
            points: Vec::new(),
            lights: Vec::new(),
        }
    }

    /// One door leaf, shut, on its car's +Z side with its middle at X = 0.
    pub fn door_leaf(self) -> Fixture {
        match self {
            Stock::Regional => door_leaf(),
            Stock::Metro => metro::door_leaf(),
        }
    }

    /// A cab's lamps, lit for leading or for the tail.
    pub fn cab_lamps(self, leads: bool) -> Fixture {
        self.cab_front(leads, 0, "")
    }

    /// A cab's lamps ([`Stock::cab_lamps`]) with, on a regional unit, its
    /// number `unit` (1 to [`UNITS`]; none for 0) painted on its face and
    /// sides, and where it goes, `destination`, lit amber in the display
    /// over its windscreen when it leads: what each cab has of its own,
    /// posed with its car.
    pub fn cab_front(self, leads: bool, unit: u8, destination: &str) -> Fixture {
        match self {
            Stock::Regional => {
                let mut fixture = cab_lamps(leads);
                if unit > 0 {
                    fixture.parts.push(Part::new(
                        "CarNumbers",
                        cab::number(&cab::number_text(unit)),
                        Material::SmoothPlastic,
                        Color3::new(0.04, 0.04, 0.045),
                    ));
                }
                if leads && !destination.trim().is_empty() {
                    fixture.parts.push(Part::new(
                        "CarDestinations",
                        cab::destination(destination),
                        Material::Neon,
                        cab::DESTINATION_LIT,
                    ));
                }
                fixture
            }
            Stock::Metro => metro::cab_lamps(leads),
        }
    }

    /// Where a car's seats stand that are MeshParts of their own, each
    /// drawn with [`Stock::seat_model`] (none for a metro, whose seats
    /// are part of its saloon).
    pub fn seat_places(self) -> Vec<SeatPlace> {
        match self {
            Stock::Regional => interior::seat_places(),
            Stock::Metro => Vec::new(),
        }
    }

    /// One seat (`which` of a pair on the car's `side`, facing its front
    /// with its back's foot at X 0), drawn in `detail`.
    pub fn seat(self, which: SeatWhich, side: f64, detail: SeatDetail) -> Fixture {
        let parts = match self {
            Stock::Regional => interior::seat(which, side, detail),
            Stock::Metro => Vec::new(),
        };
        Fixture {
            parts,
            points: Vec::new(),
            lights: Vec::new(),
        }
    }

    /// The model of [`Stock::seat`]: in fine detail, its simpler copies
    /// coarse, then plain, then nothing at all. A seat is small, so the
    /// renderer draws it fine only within about 5 m (the first copy below
    /// 30% of the screen's height: a seat's 0.7 m half diagonal at a 50
    /// degree view, 5 m away).
    pub fn seat_model(self, which: SeatWhich, side: f64) -> Option<axcenity_assets::Model> {
        let mut fine = self.seat(which, side, SeatDetail::Fine).model()?;
        let copies = [SeatDetail::Coarse, SeatDetail::Plain]
            .map(|detail| self.seat(which, side, detail).model());
        // Each copy has the same parts as the fine seat, in the same
        // order; its bounds differ a little (a tube of fewer sides is
        // narrower), so it's fitted again into the fine seat's.
        let alike = |copy: &axcenity_assets::Model| copy.primitives.len() == fine.primitives.len();
        if !copies.iter().all(|copy| copy.as_ref().is_some_and(alike)) {
            return Some(fine);
        }
        let mut copies: Vec<_> = copies
            .into_iter()
            .flatten()
            .map(|mut copy| {
                let (from, to) = (fitting(&copy), fitting(&fine));
                for primitive in &mut copy.primitives {
                    refit(primitive, from, to);
                }
                copy.primitives.into_iter()
            })
            .collect();
        for primitive in &mut fine.primitives {
            let mut lods: Vec<_> = copies
                .iter_mut()
                .filter_map(Iterator::next)
                .map(|mut lod| {
                    lod.lods.clear();
                    lod
                })
                .collect();
            lods.push(crate::nothing(primitive));
            primitive.lods = lods;
        }
        fine.drawn_within = layers::INSIDE_DRAWN_WITHIN;
        Some(fine)
    }

    /// Where the lights that light a car's saloon hang.
    pub fn saloon_lights(self, cab: bool) -> Vec<DVec3> {
        match self {
            Stock::Regional => saloon_lights()
                .into_iter()
                .map(|at| {
                    // Back from the cab, so it doesn't light the cab.
                    if cab && at.x > 0.0 {
                        at - DVec3::X * CAB_LIGHT_BACK
                    } else {
                        at
                    }
                })
                .collect(),
            Stock::Metro => metro::saloon_lights(cab),
        }
    }

    /// How far (metres) its saloon light at `at` ([`Stock::saloon_lights`])
    /// reaches: a regional cab car's nearest its cab stops at the cab's
    /// back wall, so the cab stays dark as it runs at night (lights shine
    /// through walls).
    pub fn saloon_light_reach(self, cab: bool, at: DVec3) -> f64 {
        match self {
            Stock::Regional if cab && at.x > 0.0 => cab::CAB_BACK - at.x,
            _ => SALOON_LIGHT_REACH,
        }
    }

    /// Whether its saloon lights shine only down and out (spot lights),
    /// leaving the ceiling to its own light strips: a metro car's low
    /// ceiling burned white over each all-round light.
    pub fn saloon_lights_down(self) -> bool {
        matches!(self, Stock::Metro)
    }

    /// Where a cab's headlights shine from, and which way.
    pub fn headlight(self) -> (DVec3, DVec3) {
        match self {
            Stock::Regional => headlight(),
            Stock::Metro => metro::headlight(),
        }
    }
}

/// A car's body: its length, half its width at the waist, its height.
pub const BODY_LENGTH: f64 = 22.2;
pub const HALF_WIDTH: f64 = 1.35;
pub const HEIGHT: f64 = 3.81;
/// Metres between the middles of two cars coupled together.
pub const CAR_SPACING: f64 = 22.9;
/// The bogies' middles either side of the car's, their wheelsets either
/// side of theirs, and the wheels' radius.
pub const BOGIE_CENTRES: f64 = 8.0;
const WHEELBASE: f64 = 1.3;
const WHEEL: f64 = 0.42;
/// Where a wheel's tread meets the rail, out from the middle.
pub const TREAD: f64 = 0.75;
/// The body's bottom edge, its waist and its cant rail (where the roof
/// begins) over the rails.
const SOLE: f64 = 1.0;
const WAIST: f64 = 1.95;
const CANT_RAIL: f64 = 3.2;
/// The side windows' openings, bottom and top.
const WINDOW_BOTTOM: f64 = 2.04;
const WINDOW_TOP: f64 = 2.8;
/// How far the cab end leans back above the waist, and how round its
/// edges are.
const RAKE: f64 = 10.0;
const CORNER: f64 = 0.12;
const DOME: f64 = 0.45;
/// How far back from the cab's face its yellow runs.
const CAB_WRAP: f64 = 0.9;
/// The rings an end's flat face closes in with.
const CAP_RINGS: usize = 5;

/// A made-up livery: silver grey with a dark window band and an amber
/// line low down; the cab's face warning yellow, as every train's must be.
const BODY: Color3 = Color3::new(0.6, 0.62, 0.64);
const CAB: Color3 = Color3::new(0.96, 0.76, 0.06);
const ROOF: Color3 = Color3::new(0.36, 0.37, 0.38);

/// The body's section, metres (across, up), anticlockwise seen from the
/// front: upright sides with rounded feet, leaning in above the waist, a
/// curved roof.
fn section() -> Vec<DVec2> {
    let mut right = vec![
        DVec2::new(1.18, SOLE),
        DVec2::new(1.29, SOLE + 0.03),
        DVec2::new(1.34, SOLE + 0.1),
        // The doorways' sills.
        DVec2::new(1.3417, trim::DOOR_BOTTOM),
        DVec2::new(HALF_WIDTH, SOLE + 0.22),
        DVec2::new(HALF_WIDTH, WAIST),
        // The window openings' bottom and top edges.
        DVec2::new(
            HALF_WIDTH - 0.02 * (WINDOW_BOTTOM - WAIST) / 0.65,
            WINDOW_BOTTOM,
        ),
        DVec2::new(1.33, 2.6),
        DVec2::new(1.33 - 0.09 * (WINDOW_TOP - 2.6) / 0.6, WINDOW_TOP),
        // The doorways' heads.
        DVec2::new(1.33 - 0.09 * (trim::DOOR_TOP - 2.6) / 0.6, trim::DOOR_TOP),
        DVec2::new(1.24, CANT_RAIL),
    ];
    // The roof: an arc from the cant rail to the middle.
    let (a, b) = (DVec2::new(1.24, CANT_RAIL), DVec2::new(0.0, HEIGHT));
    for k in 1..=8 {
        let t = k as f64 / 8.0;
        let angle = t * std::f64::consts::FRAC_PI_2;
        right.push(DVec2::new(
            a.x * angle.cos(),
            a.y + (b.y - a.y) * angle.sin().powf(0.8),
        ));
    }
    right.pop();
    let mut all = vec![DVec2::new(0.0, SOLE)];
    all.extend(right.iter().copied());
    all.push(b);
    all.extend(right.iter().rev().map(|p| DVec2::new(-p.x, p.y)));
    all
}

/// The point of `section` `inset` metres in along its inward normal at
/// corner `i`.
pub(super) fn inset(section: &[DVec2], i: usize, by: f64) -> DVec2 {
    let n = section.len();
    let (prev, here, next) = (section[(i + n - 1) % n], section[i], section[(i + 1) % n]);
    let normal = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        // Anticlockwise: inward is to the left.
        DVec2::new(-d.y, d.x)
    };
    let inward = (normal(prev, here) + normal(here, next)).normalize_or_zero();
    here + inward * by
}

/// How far an end's edge at section point `p` is rounded over: the
/// cab's sides turn tightly onto its nearly flat face and its roof comes
/// down over it in a short dome; the gangway end is only eased.
fn rounding(cab: bool, p: DVec2) -> f64 {
    if !cab {
        return 0.08;
    }
    let t = ((p.y - CANT_RAIL) / (HEIGHT - CANT_RAIL)).clamp(0.0, 1.0);
    CORNER + (DOME - CORNER) * t * t * (3.0 - 2.0 * t)
}

/// Where the cab's face is at height `y`, metres along from the car's
/// middle: upright to the waist, leaning back above it.
fn face_at(y: f64) -> f64 {
    BODY_LENGTH / 2.0 - RAKE.to_radians().tan() * (y - WAIST).max(0.0)
}

/// The cab face's outward normal at height `y`.
fn face_normal(y: f64) -> DVec3 {
    if y > WAIST {
        DVec3::new(1.0, RAKE.to_radians().tan(), 0.0).normalize()
    } else {
        DVec3::X
    }
}

/// How many unit numbers there are ([`Stock::cab_front`]); trains share
/// them round.
pub const UNITS: u8 = 60;

/// Which unit number (1 to [`UNITS`]) the `k`th train named `name` has
/// (a line's trains count on from its first): the same each time it's
/// made.
pub fn unit_for(name: &str, k: usize) -> u8 {
    // FNV-1a: a short, steady hash.
    let hash = name.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    1 + ((hash as usize + k) % usize::from(UNITS)) as u8
}

/// A car of the unit: its body, the frame under it and its bogies, with
/// its cab at its front (+X) when `cab`.
pub fn regional_car(cab: bool) -> Fixture {
    let section = section();
    let n = section.len();
    let half = BODY_LENGTH / 2.0;
    let at = |x: f64, p: DVec2| DVec3::new(m(x), m(p.y), m(p.x));
    let end = |front: f64, cab: bool| {
        let face = |p: DVec2| if cab { face_at(p.y) } else { half };
        end_rings(&section, half, front, face, |p| rounding(cab, p))
    };
    // The body from the gangway end's face to just behind the cab, and
    // the cab's own skin from there over its face: one shell, the cab
    // its own part for its warning yellow.
    let split: Vec<DVec3> = section.iter().map(|&p| at(half - CAB_WRAP, p)).collect();
    let mut rings: Vec<Vec<DVec3>> = end(-1.0, false).into_iter().rev().collect();
    // A ring at each side window's and doorway's ends, and the skin left
    // open between the two over its opening: for the glass and the seats
    // behind it, and for the doors to slide away from.
    let first_window = rings.len();
    let mut openings: Vec<(f64, f64, (f64, f64))> = trim::side_windows()
        .into_iter()
        .map(|(x0, x1)| (x0, x1, (WINDOW_BOTTOM, WINDOW_TOP)))
        .collect();
    for c in [-trim::DOOR_AT, trim::DOOR_AT] {
        openings.push((
            c - trim::DOOR_HALF,
            c + trim::DOOR_HALF,
            (trim::DOOR_BOTTOM, trim::DOOR_TOP),
        ));
    }
    openings.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(x0, x1, _) in &openings {
        rings.push(section.iter().map(|&p| at(x0, p)).collect());
        rings.push(section.iter().map(|&p| at(x1, p)).collect());
    }
    rings.push(split.clone());
    let opening = |r: usize, i: usize| {
        let Some(k) = r.checked_sub(first_window).filter(|k| k.is_multiple_of(2)) else {
            return false;
        };
        let Some(&(_, _, (y0, y1))) = openings.get(k / 2) else {
            return false;
        };
        let (a, b) = (section[i], section[(i + 1) % n]);
        a.x.abs() > 1.2 && b.x.abs() > 1.2 && a.y.min(b.y) >= y0 - 1e-9 && a.y.max(b.y) <= y1 + 1e-9
    };
    let mut shell = Body::default();
    skin(
        &mut shell,
        &rings,
        (SOLE + HEIGHT) / 2.0,
        |r, _| (r < CAP_RINGS).then_some(-DVec3::X),
        opening,
    );
    let mut cab_rings = vec![split];
    cab_rings.extend(end(1.0, cab));
    // A cab's face is its own sheet, open at the windscreens (its rim the
    // rounding's last ring); a gangway end's closes in rings.
    if cab {
        cab_rings.truncate(cab_rings.len() - CAP_RINGS);
    }
    let last = cab_rings.len() - CAP_RINGS;
    let mut front = Body::default();
    skin(
        &mut front,
        &cab_rings,
        (SOLE + HEIGHT) / 2.0,
        |r, _| (!cab && r >= last).then_some(DVec3::X),
        |_, _| false,
    );
    // The rim, from the bottom middle up the +Z side to the top middle.
    let top = section
        .iter()
        .position(|p| p.x == 0.0 && p.y == HEIGHT)
        .unwrap_or(n / 2);
    let rim: Vec<DVec2> = (0..=top)
        .map(|i| inset(&section, i, rounding(true, section[i])))
        .collect();
    if cab {
        shapes::add(&mut front, cab::face(&rim));
        shapes::add(&mut front, cab::reveals());
    }
    let mut parts = vec![Part::new("CarBodies", shell, Material::SmoothPlastic, BODY)];
    if cab {
        parts.push(Part::new("CarCabs", front, Material::SmoothPlastic, CAB));
    } else {
        shapes::add(&mut parts[0].body, front);
    }
    parts.extend(roof(&section, cab));
    parts.extend(roof_gear::gear(cab));
    parts.extend(trim::dress(cab));
    if cab {
        // The rim's half width at a height on its upright stretch.
        let rim_at = |y: f64| {
            let k = rim
                .windows(2)
                .position(|p| p[0].y > SOLE + 0.2 && y <= p[1].y)
                .unwrap_or(rim.len() - 2);
            let (a, b) = (rim[k], rim[k + 1]);
            a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y).max(1e-9)).clamp(0.0, 1.0)
        };
        parts.extend(cab::front(&section, rim_at));
    }
    parts.extend(interior::fit(cab));
    parts.extend(running_gear::under(cab));
    parts.push(collision(cab));
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// An end's rings, in units, for a body of `section` whose sides run to
/// `half` metres either side of its middle: each point rounded over
/// `rounding(point)` from the sides onto the end's face (at `face(p)`
/// metres along at section point `p`, toward `front`, +1 or -1), then the face itself closed
/// in rings shrinking to its middle, so it shades as one flat (or bent)
/// face.
pub(super) fn end_rings(
    section: &[DVec2],
    half: f64,
    front: f64,
    face: impl Fn(DVec2) -> f64,
    rounding: impl Fn(DVec2) -> f64,
) -> Vec<Vec<DVec3>> {
    let n = section.len();
    let at = |x: f64, p: DVec2| DVec3::new(m(x), m(p.y), m(p.x));
    let mut rings = Vec::new();
    for k in 0..=6 {
        let theta = k as f64 / 6.0 * std::f64::consts::FRAC_PI_2;
        let ring = (0..n)
            .map(|i| {
                let round = rounding(section[i]);
                let p = inset(section, i, round * (1.0 - theta.cos()));
                let x = face(p) - half + (half - round + round * theta.sin());
                at(front * x, p)
            })
            .collect();
        rings.push(ring);
    }
    let rim: Vec<DVec2> = (0..n)
        .map(|i| inset(section, i, rounding(section[i])))
        .collect();
    let centre = rim.iter().copied().sum::<DVec2>() / n as f64;
    for k in 1..=CAP_RINGS {
        let s = k as f64 / CAP_RINGS as f64;
        let ring = rim
            .iter()
            .map(|&q| {
                let p = centre + (q - centre) * (1.0 - s);
                at(front * face(p), p)
            })
            .collect();
        rings.push(ring);
    }
    rings
}

/// One leaf of a car's sliding plug doors, shut, on its +Z side with its
/// middle at X = 0 (see [`trim::door_leaf`]).
pub fn door_leaf() -> Fixture {
    Fixture {
        parts: trim::door_leaf(),
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// Half a door leaf's width, metres.
pub const LEAF_HALF: f64 = trim::LEAF_HALF;
/// The middles of a car's doorways along it, metres from its middle,
/// half a doorway's width, its head over the rails, and how far out from
/// the car's middle the step under it reaches.
pub const DOORWAYS: [f64; 2] = [-trim::DOOR_AT, trim::DOOR_AT];
pub const DOOR_HALF: f64 = trim::DOOR_HALF;
pub const DOOR_TOP: f64 = trim::DOOR_TOP;
pub const STEP_OUT: f64 = trim::STEP_OUT;

/// A cab's lamps in the car's own space: white headlights lit when its
/// end `leads`, red tail lights lit when it doesn't.
pub fn cab_lamps(leads: bool) -> Fixture {
    Fixture {
        parts: cab::lamps(leads, !leads),
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A model's middle and its size along each axis (1 along a flat one),
/// which fitting it into the 1 x 1 x 1 cube took away and divided by.
fn fitting(model: &axcenity_assets::Model) -> (glam::Vec3, glam::Vec3) {
    let size = glam::Vec3::from(model.size);
    (
        glam::Vec3::from(model.center),
        glam::Vec3::select(size.cmpgt(glam::Vec3::ZERO), size, glam::Vec3::ONE),
    )
}

/// `primitive`, fitted into a model whose middle and size are `from`
/// ([`fitting`]), fitted into one whose are `to` instead: its corners
/// put back where they were and fitted again, and its normals and
/// tangents leaned as that fitting leans them.
fn refit(
    primitive: &mut axcenity_assets::Primitive,
    (from_center, from_size): (glam::Vec3, glam::Vec3),
    (to_center, to_size): (glam::Vec3, glam::Vec3),
) {
    for p in &mut primitive.positions {
        *p = ((glam::Vec3::from(*p) * from_size + from_center - to_center) / to_size).to_array();
    }
    for n in &mut primitive.normals {
        *n = (glam::Vec3::from(*n) / from_size * to_size)
            .normalize_or_zero()
            .to_array();
    }
    for t in &mut primitive.tangents {
        let along = (glam::Vec3::new(t[0], t[1], t[2]) * from_size / to_size).normalize_or_zero();
        *t = [along.x, along.y, along.z, t[3]];
    }
}

/// Metres a saloon light reaches, and how far back from its place a cab
/// car's light nearest the cab moves.
pub const SALOON_LIGHT_REACH: f64 = 6.5;
const CAB_LIGHT_BACK: f64 = 1.0;

/// Where the lights that light a car's saloon hang, metres in its space.
pub fn saloon_lights() -> Vec<DVec3> {
    interior::lights()
}

/// Where a cab's headlights shine from (metres in its car's space) and
/// which way: ahead from between its lamps, a little down, its beam's
/// middle on the track some 20 m ahead (its spread lights it from a few
/// metres out to past 40).
pub fn headlight() -> (DVec3, DVec3) {
    (
        DVec3::new(face_at(1.5) + 0.1, 1.5, 0.0),
        DVec3::new(1.0, -0.06, 0.0).normalize(),
    )
}

/// What a car collides as, inside and out: a floor to stand on, side
/// walls open at the doorways, the roof, each end (the cab shut off) and
/// the frame under the floor; drawn not at all. Its doors' leaves collide
/// on their own, so a closed door shuts its doorway.
fn collision(cab: bool) -> Part {
    let half = BODY_LENGTH / 2.0;
    let mut body = Body::default();
    let mut solid = |a: [f64; 3], b: [f64; 3]| {
        body.pieces.extend(shapes::mbox(a, b, 0.0, true).pieces);
    };
    let (x0, x1) = (-half + 0.05, half - 0.05);
    solid(
        [x0, 0.85, -HALF_WIDTH],
        [x1, interior::FLOOR_AT, HALF_WIDTH],
    );
    solid([x0 + 1.5, 0.35, -1.2], [x1 - 1.5, 0.85, 1.2]);
    let mut from = x0;
    let mut doorways = vec![-trim::DOOR_AT, trim::DOOR_AT];
    doorways.push(f64::INFINITY);
    for c in doorways {
        let to = (c - trim::DOOR_HALF).min(x1);
        for s in [-1.0, 1.0] {
            let (z0, z1) = (s * 1.22, s * HALF_WIDTH);
            solid(
                [from, interior::FLOOR_AT, z0.min(z1)],
                [to, CANT_RAIL, z0.max(z1)],
            );
            if c.is_finite() {
                // Over the doorway.
                solid(
                    [to, trim::DOOR_TOP, z0.min(z1)],
                    [c + trim::DOOR_HALF, CANT_RAIL, z0.max(z1)],
                );
            }
        }
        from = c + trim::DOOR_HALF;
    }
    // The step under each doorway.
    for c in [-trim::DOOR_AT, trim::DOOR_AT] {
        for s in [-1.0, 1.0] {
            let (z0, z1) = (s * (HALF_WIDTH - 0.05), s * trim::STEP_OUT);
            solid(
                [c - trim::DOOR_HALF + 0.05, trim::STEP_AT - 0.06, z0.min(z1)],
                [c + trim::DOOR_HALF - 0.05, trim::STEP_AT, z0.max(z1)],
            );
        }
    }
    // The ceiling: its flat middle, and its coves down to the walls.
    solid(
        [x0, interior::CEILING_MIDDLE, -0.72],
        [x1, HEIGHT - 0.1, 0.72],
    );
    for s in [-1.0, 1.0] {
        let (z0, z1): (f64, f64) = (s * 0.72, s * 1.3);
        solid(
            [x0, interior::CEILING, z0.min(z1)],
            [x1, HEIGHT - 0.1, z0.max(z1)],
        );
    }
    // The glass screens between the vestibules and the seats.
    for (x, from, to) in interior::screens() {
        for s in [-1.0, 1.0] {
            let (z0, z1) = (s * from, s * to);
            solid(
                [x - 0.01, interior::FLOOR_AT, z0.min(z1)],
                [x + 0.01, 2.45, z0.max(z1)],
            );
        }
    }
    solid([x0, interior::FLOOR_AT, -1.3], [x0 + 0.25, CANT_RAIL, 1.3]);
    let cab_wall = if cab { half - 1.5 } else { x1 - 0.25 };
    solid([cab_wall, interior::FLOOR_AT, -1.3], [x1, CANT_RAIL, 1.3]);
    Part::new("CarCollision", body, Material::SmoothPlastic, BODY).colliding()
}

/// The roof: a darker sheet over the shell from one cant rail to the
/// other, from the gangway end to the cab's yellow, with a rain strip
/// along each edge.
fn roof(section: &[DVec2], cab: bool) -> [Part; 2] {
    let half = BODY_LENGTH / 2.0;
    let arc: Vec<DVec2> = section
        .iter()
        .copied()
        .filter(|p| p.y >= CANT_RAIL - 1e-9)
        .collect();
    let last = arc.len() - 1;
    // Each point a little out along the arc's outward normal.
    let out: Vec<DVec2> = (0..=last)
        .map(|j| {
            let d = arc[(j + 1).min(last)] - arc[j.saturating_sub(1)];
            arc[j] + DVec2::new(d.y, -d.x).normalize_or_zero() * 0.008
        })
        .collect();
    let (x0, x1) = (-half + 0.1, if cab { half - CAB_WRAP } else { half - 0.1 });
    let sheet = shapes::surface(8, last, |u, v| {
        let t = v * last as f64;
        let j = (t.floor() as usize).min(last - 1);
        let p = out[j].lerp(out[j + 1], t - j as f64);
        DVec3::new(m(x0 + (x1 - x0) * u), m(p.y), m(p.x))
    });
    let mut strips = Body::default();
    for p in [arc[0], arc[last]] {
        let p = DVec3::new(0.0, m(p.y + 0.012), m(p.x + p.x.signum() * 0.012));
        shapes::add(
            &mut strips,
            shapes::tube(&[p + DVec3::X * m(x0), p + DVec3::X * m(x1)], m(0.022), 8),
        );
    }
    [
        Part::new("CarRoofs", sheet, Material::SmoothPlastic, ROOF),
        Part::new(
            "CarRainStrips",
            strips,
            Material::Plastic,
            Color3::new(0.1, 0.1, 0.11),
        ),
    ]
}

/// A smooth skin through `rings` (each round the car, the same number of
/// points), wound to face out from a long line `middle` metres up: each point's normal the average of the
/// faces round it, or `fixed(ring, point)` where that gives one (a flat
/// face's own); the face from ring `r` and point `i` left out where
/// `open(r, i)`.
pub(super) fn skin(
    body: &mut Body,
    rings: &[Vec<DVec3>],
    middle: f64,
    fixed: impl Fn(usize, DVec3) -> Option<DVec3>,
    open: impl Fn(usize, usize) -> bool,
) {
    let n = rings[0].len();
    let start = body.positions.len() as u32;
    let mut normals = vec![DVec3::ZERO; rings.len() * n];
    let index = |r: usize, i: usize| r * n + i % n;
    let p = |k: usize| rings[k / n][k % n];
    let corners = |r: usize, i: usize| {
        [
            index(r, i),
            index(r, i + 1),
            index(r + 1, i + 1),
            index(r + 1, i),
        ]
    };
    // A face's normal as it's wound, (0, 1, 2) and (0, 2, 3).
    let normal_of = |c: [usize; 4]| {
        (p(c[1]) - p(c[0])).cross(p(c[2]) - p(c[0])) + (p(c[2]) - p(c[0])).cross(p(c[3]) - p(c[0]))
    };
    // One winding for the whole skin: the one whose faces, taken
    // together, point away from the car's long middle line.
    let axis_height = m(middle);
    let mut outwards = 0.0;
    let mut faces = Vec::new();
    for r in 0..rings.len() - 1 {
        for i in 0..n {
            let c = corners(r, i);
            let middle = c.iter().map(|&k| p(k)).sum::<DVec3>() / 4.0;
            outwards += normal_of(c).dot(DVec3::new(0.0, middle.y - axis_height, middle.z));
            faces.push(c);
        }
    }
    let flip = outwards < 0.0;
    for &c in &faces {
        let normal = if flip { -normal_of(c) } else { normal_of(c) };
        for &k in &c {
            normals[k] += normal;
        }
    }
    for (r, ring) in rings.iter().enumerate() {
        for (i, p) in ring.iter().enumerate() {
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.uvs.push([0.0, 0.0]);
            let normal = fixed(r, *p)
                .unwrap_or(normals[r * n + i])
                .normalize_or_zero();
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        }
    }
    for (f, c) in faces.into_iter().enumerate() {
        // Left open (a window's opening): still counted in its corners'
        // normals, so the skin round it stays smooth.
        if open(f / n, f % n) {
            continue;
        }
        let c = c.map(|k| start + k as u32);
        if flip {
            body.indices.extend([c[0], c[2], c[1], c[0], c[3], c[2]]);
        } else {
            body.indices.extend([c[0], c[1], c[2], c[0], c[2], c[3]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seat triangles drawn from `eye` (metres in the car's space)
    /// with a 50 degree view, each seat at the level the renderer picks
    /// for it (its `lod::LOD_SCREEN_SIZES`), and how many seats are fine.
    fn seat_triangles_seen_from(stock: Stock, eye: DVec3) -> (usize, usize) {
        const SCREEN: [f64; 3] = [0.3, 0.12, 0.05];
        let tan_half = 25f64.to_radians().tan();
        let mut models = std::collections::HashMap::new();
        let (mut triangles, mut fine) = (0, 0);
        for place in stock.seat_places() {
            let ahead = place.facing > 0.0;
            let right = (place.side > 0.0) == ahead;
            let model = models.entry((place.which, right)).or_insert_with(|| {
                stock
                    .seat_model(place.which, if right { 1.0 } else { -1.0 })
                    .unwrap()
            });
            let center = DVec3::from(model.center.map(f64::from)) * 0.35;
            let center = if ahead {
                center + DVec3::X * place.back
            } else {
                DVec3::new(place.back - center.x, center.y, -center.z)
            };
            let radius = DVec3::from(model.size.map(f64::from)).length() * 0.35 / 2.0;
            let size = radius / (center.distance(eye) * tan_half);
            let level = SCREEN.iter().filter(|&&s| size < s).count();
            fine += usize::from(level == 0);
            triangles += model
                .primitives
                .iter()
                .map(|p| match level {
                    0 => p.indices.len() / 3,
                    _ => p.lods[level - 1].indices.len() / 3,
                })
                .sum::<usize>();
        }
        (triangles, fine)
    }

    #[test]
    fn coupled_cars_clear_each_other_on_the_tightest_curve_they_look_right_on() {
        for stock in [Stock::Regional, Stock::Metro] {
            let straight = stock.ends_gap_on_curve(1e9);
            let sizes = stock.sizes();
            assert!(
                (straight - (sizes.spacing - sizes.length)).abs() < 1e-3,
                "{stock:?}"
            );
            // On the tightest curve a railway takes, the corners meet.
            assert!(stock.ends_gap_on_curve(25.0) < 0.0, "{stock:?}");
            // Where they look right, they're well clear.
            assert!(
                stock.ends_gap_on_curve(stock.tightest_curve()) > 0.1,
                "{stock:?}"
            );
        }
        // Where they first clear (metres), as the docs say.
        for (stock, clear) in [(Stock::Regional, 34.0), (Stock::Metro, 50.0)] {
            assert!(stock.ends_gap_on_curve(clear - 1.5) < 0.0, "{stock:?}");
            assert!(stock.ends_gap_on_curve(clear + 1.5) > 0.0, "{stock:?}");
        }
        // The track tool's note: on a 25 m bend the cars touch, on a 60 m
        // one they only swing wide, and from where they look right on
        // there's no note.
        for stock in [Stock::Regional, Stock::Metro] {
            let fit = stock.bend_fit(25.0).unwrap();
            assert!(fit.cars_touch, "{stock:?}");
            assert_eq!(fit.looks_right_from_m, stock.tightest_curve());
            assert!(!stock.bend_fit(60.0).unwrap().cars_touch, "{stock:?}");
            assert_eq!(stock.bend_fit(stock.tightest_curve()), None);
        }
    }

    #[test]
    fn a_car_draws_its_seats_finely_only_near_and_under_60k_triangles() {
        let stock = Stock::Regional;
        assert_eq!(stock.seat_places().len(), 60);
        for which in [SeatWhich::Aisle, SeatWhich::Window] {
            // A fine seat with simpler copies for farther off.
            let model = stock.seat_model(which, 1.0).unwrap();
            assert!(
                model.primitives.iter().all(|p| p.lods.len() == 3),
                "{which:?}"
            );
        }
        let floor = interior::FLOOR_AT;
        // Sitting in the middle of the car, standing in its aisle, and
        // looking in from 10 m off its side.
        for (eye, near) in [
            (DVec3::new(0.3, floor + 1.2, 0.5), true),
            (DVec3::new(2.0, floor + 1.6, 0.0), true),
            (DVec3::new(0.0, floor + 1.6, 10.0), false),
        ] {
            let (triangles, fine) = seat_triangles_seen_from(stock, eye);
            assert!(triangles < 60_000, "{eye}: {triangles}");
            if near {
                // The seats round them fine, the far end's not.
                assert!((4..56).contains(&fine), "{eye}: {fine} fine");
            } else {
                assert_eq!(fine, 0, "{eye}");
            }
        }
    }

    /// The signed volume a body's triangles close: positive when they face
    /// out (the window openings, small beside it, aside).
    fn volume(body: &Body) -> f64 {
        body.indices
            .chunks(3)
            .map(|t| {
                let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
                p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0
            })
            .sum()
    }

    #[test]
    fn its_wheels_stand_on_both_rails() {
        // Each wheel's flange inside the rail's inner face, its tread over
        // the rail's head, the same on both sides.
        let car = regional_car(true);
        let wheels = &car
            .parts
            .iter()
            .find(|p| p.name == "CarWheels")
            .unwrap()
            .body;
        let axles: Vec<f64> = [-BOGIE_CENTRES, BOGIE_CENTRES]
            .iter()
            .flat_map(|b| [b - WHEELBASE, b + WHEELBASE])
            .collect();
        let (mut flange, mut tread) = (Vec::new(), Vec::new());
        for p in &wheels.positions {
            let [x, y, z] = p.map(|v| f64::from(v) * 0.35);
            let axle = axles
                .iter()
                .copied()
                .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
                .unwrap();
            let r = ((x - axle).powi(2) + (y - WHEEL).powi(2)).sqrt();
            if (r - (WHEEL + 0.03)).abs() < 0.005 {
                flange.push(z.abs());
            } else if (r - WHEEL).abs() < 0.012 && z.abs() > 0.5 {
                tread.push(z.abs());
            }
        }
        assert!(!flange.is_empty() && !tread.is_empty());
        let widest = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        let narrowest = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let (gauge, head) = (
            crate::rail::GAUGE / 2.0,
            crate::rail::GAUGE / 2.0 + super::super::HEAD / 2.0,
        );
        assert!(widest(&flange) < gauge, "flange out to {}", widest(&flange));
        assert!(
            narrowest(&tread) < head && widest(&tread) > head,
            "tread {} to {}",
            narrowest(&tread),
            widest(&tread)
        );
        let (lo, hi) = wheels
            .positions
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p[2]), hi.max(p[2]))
            });
        assert!((lo + hi).abs() < 1e-3, "{lo} {hi}");
    }

    #[test]
    fn a_cars_body_is_closed_and_faces_out() {
        let car = regional_car(true);
        let shell = |name| volume(&car.parts.iter().find(|p| p.name == name).unwrap().body);
        let v = (shell("CarBodies") + shell("CarCabs")) * 0.35f64.powi(3);
        eprintln!("volume {v}");
        // About its length by its width by its height, less its rounding.
        assert!(
            v > 0.8 * BODY_LENGTH * 2.0 * HALF_WIDTH * (HEIGHT - SOLE) * 0.85,
            "{v}"
        );
    }

    /// How far (metres) along `way` from `from` (metres) the ray first
    /// meets `body`'s triangles, if it does.
    fn ray_hit(body: &Body, from: DVec3, way: DVec3) -> Option<f64> {
        let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from)) * 0.35;
        body.indices
            .chunks(3)
            .filter_map(|t| {
                // Möller and Trumbore's test.
                let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                let (e1, e2) = (b - a, c - a);
                let q = way.cross(e2);
                let det = e1.dot(q);
                if det.abs() < 1e-12 {
                    return None;
                }
                let o = from - a;
                let u = o.dot(q) / det;
                let r = o.cross(e1);
                let v = way.dot(r) / det;
                let d = e2.dot(r) / det;
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d > 0.0).then_some(d)
            })
            .min_by(f64::total_cmp)
    }

    #[test]
    fn its_windscreens_open_onto_a_lined_cab_and_each_unit_has_its_own_number() {
        let car = regional_car(true);
        let body = |name| &car.parts.iter().find(|p| p.name == name).unwrap().body;
        let (skin, glass, lining) = (
            body("CarCabs"),
            body("CarWindscreens"),
            body("CarCabLining"),
        );
        for s in [-1.0, 1.0] {
            let middle = s * (cab::SCREEN_IN + cab::SCREEN_OUT) / 2.0;
            for y in [cab::SCREEN_LOW + 0.1, 2.3, cab::SCREEN_HIGH - 0.1] {
                // Looking in from 5 m ahead, a little above: through the
                // glass onto the cab's lining, the skin no nearer.
                let to = DVec3::new(face_at(y), y, middle);
                let from = to + DVec3::new(5.0, 0.4, s * 0.5);
                let way = (to - from).normalize();
                let through = ray_hit(glass, from, way).expect("the glass");
                let behind = ray_hit(lining, from, way).expect("the cab's lining");
                assert!(through < behind, "{s} {y}");
                assert!(
                    ray_hit(skin, from, way).is_none_or(|d| d > behind),
                    "{s} {y}: the face is shut over its windscreen"
                );
            }
        }
        // Beside them, on the gangway door's side, the face is shut.
        let to = DVec3::new(face_at(2.3), 2.3, 0.6);
        let from = to + DVec3::new(5.0, 0.0, 0.0);
        assert!(ray_hit(skin, from, -DVec3::X).is_some_and(|d| (d - 5.0).abs() < 0.01));
        // Each train's number is its own and steady, and painted on its
        // cabs' faces.
        let units: std::collections::HashSet<u8> =
            (0..6).map(|k| unit_for("Red line", k)).collect();
        assert_eq!(units.len(), 6);
        assert!(units.iter().all(|u| (1..=UNITS).contains(u)));
        assert_eq!(unit_for("Train", 0), unit_for("Train", 0));
        let front = Stock::Regional.cab_front(true, unit_for("Train", 0), "Harbor Point");
        let number = &front
            .parts
            .iter()
            .find(|p| p.name == "CarNumbers")
            .unwrap()
            .body;
        let ahead = number
            .positions
            .iter()
            .map(|p| f64::from(p[0]) * 0.35)
            .fold(f64::MIN, f64::max);
        assert!((ahead - face_at(1.3)).abs() < 0.01, "{ahead}");
        // On the face, it ends clear of the gangway's rubber.
        let inmost = number
            .positions
            .iter()
            .filter(|p| f64::from(p[0]) * 0.35 > face_at(1.3) - 0.05)
            .map(|p| f64::from(p[2]).abs() * 0.35)
            .fold(f64::MAX, f64::min);
        assert!(inmost > 0.68 + 0.05, "{inmost}");
        assert!(
            Stock::Regional
                .cab_lamps(true)
                .parts
                .iter()
                .all(|p| p.name != "CarNumbers")
        );
        // Where it goes, lit, inside its display's box; nothing lit on a
        // cab that doesn't lead, and the same bounds either way.
        let metres = |fixture: &Fixture, name: &str| -> Vec<DVec3> {
            fixture
                .parts
                .iter()
                .filter(|p| p.name == name)
                .flat_map(|p| p.body.positions.iter())
                .map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into()) * 0.35)
                .collect()
        };
        let words = metres(&front, "CarDestinations");
        assert!(!words.is_empty());
        assert!(
            front
                .parts
                .iter()
                .any(|p| p.name == "CarDestinations" && p.material == Material::Neon)
        );
        let ((z0, z1), (y0, y1)) = cab::DESTINATION;
        assert!(
            words
                .iter()
                .all(|p| (z0..=z1).contains(&p.z) && (y0..=y1).contains(&p.y)),
            "the words run off their box"
        );
        let trailing = Stock::Regional.cab_front(false, unit_for("Train", 0), "Harbor Point");
        assert!(metres(&trailing, "CarDestinations").is_empty());
        let reach = |fixture: &Fixture| {
            let all: Vec<DVec3> = fixture
                .parts
                .iter()
                .flat_map(|p| p.body.positions.iter())
                .map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into()))
                .collect();
            let low = all.iter().fold(DVec3::MAX, |a, &b| a.min(b));
            let high = all.iter().fold(DVec3::MIN, |a, &b| a.max(b));
            (low, high)
        };
        let (a, b) = (reach(&front), reach(&trailing));
        assert!(
            (a.0 - b.0).length() < 1e-6 && (a.1 - b.1).length() < 1e-6,
            "{a:?} {b:?}"
        );
    }

    /// The gangway door's rubber surround ends level on the plow's top,
    /// every rib together, so the plow doesn't cut it into a saw-tooth.
    #[test]
    fn the_gangway_rubber_ends_level_over_the_plow() {
        let car = regional_car(true);
        let rubber = &car
            .parts
            .iter()
            .find(|p| p.name == "CarGangwayRubber")
            .unwrap()
            .body;
        let low = rubber
            .positions
            .iter()
            .map(|p| f64::from(p[1]) * 0.35)
            .fold(f64::MAX, f64::min);
        // The plow's top is a quarter metre over the body's bottom edge.
        assert!(low > SOLE + 0.2, "{low}");
        assert!(low < SOLE + 0.27, "{low}");
    }

    #[test]
    fn its_saloon_is_fitted_out_for_riders_and_leaves_the_doorways_clear() {
        let car = regional_car(true);
        let part = |name: &str| {
            &car.parts
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("no {name}"))
                .body
        };
        let metres = |body: &Body| -> Vec<DVec3> {
            body.positions
                .iter()
                .map(|p| DVec3::from(p.map(f64::from)) * 0.35)
                .collect()
        };
        // Room to stand: 2.2 m and more over the floor down the aisle.
        let ceiling = metres(part("CarCeilings"));
        let low = ceiling
            .iter()
            .filter(|p| p.z.abs() < 0.3)
            .fold(f64::MAX, |a, p| a.min(p.y));
        assert!(low - interior::FLOOR_AT > 2.2, "{low}");
        // Its light strips glow, just under the ceiling.
        let lights = car
            .parts
            .iter()
            .find(|p| p.name == "CarCeilingLights")
            .unwrap();
        assert_eq!(lights.material, Material::Neon);
        assert!(metres(&lights.body).iter().all(|p| p.y > 3.3));
        // The racks over the windows, out of the way of heads.
        let racks = metres(part("CarLuggageRacks"));
        assert!(racks.iter().all(|p| p.y > WINDOW_TOP && p.z.abs() > 0.89));
        // The seats (MeshParts of their own) and floor are patterned.
        let seat = Stock::Regional.seat(SeatWhich::Aisle, 1.0, SeatDetail::Fine);
        for name in ["CarSeats", "CarFloors"] {
            let finish = car
                .parts
                .iter()
                .chain(&seat.parts)
                .find(|p| p.name == name)
                .unwrap();
            assert!(
                finish
                    .finish
                    .as_ref()
                    .is_some_and(|f| f.base_color_texture.is_some()),
                "{name}"
            );
        }
        // Nothing stands in a doorway's way in to the aisle: the poles
        // and screens are either side of it.
        for name in ["CarGrabPoles", "CarScreens"] {
            for p in metres(part(name)) {
                for c in DOORWAYS {
                    assert!(
                        (p.x - c).abs() > DOOR_HALF || p.y > 2.3 || p.y < interior::FLOOR_AT + 0.01,
                        "{name} at {p:?} in the doorway at {c}"
                    );
                }
            }
        }
        assert_eq!(saloon_lights().len(), 3);
    }
}
