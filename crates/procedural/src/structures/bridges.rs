//! A bridge's span: its deck, what holds it up (concrete or steel girders
//! on bents or hammerhead piers, `bridges/girders.rs`; a box
//! on columns, stone arches, steel trusses, or towers and cables) and an
//! abutment at each end, where the ramp's fill stops.
//!
//! Every size is in units (0.35 m), across the road from its line (X,
//! right) and up from it (Y), as the road's own profiles are.

use std::f64::consts::PI;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{
    Frame, add, block, frame_at, hexahedron, loft, member, mirrored, prism, rect, resample,
};
use super::{BridgeKind, ground_beside, piece, put, top_of};
use crate::elevation::SKIRT_RUN;
use crate::paths::PathSettings;
use crate::road_props::PropSettings;
use crate::roads::Piece;
use crate::structures::RoadBelow;
use axcenity_core::units::METRES_PER_UNIT;

mod abutments;
mod deck;
pub use abutments::{BRIDGE_PANEL_DARK_MATERIAL, BRIDGE_PANEL_GREY_MATERIAL};
mod girders;
mod trestle;

/// The material file of a bridge's cast concrete: plywood form panels
/// with their joints and tie holes, and rain stains run down it (piers,
/// caps, girders, deck edges, parapets, abutments).
pub const BRIDGE_CONCRETE_MATERIAL: &str = "assets/materials/BridgeConcrete.material.json";
/// The material file of a steel girder bridge's girders: weathering
/// steel's dark brown patina.
pub const WEATHERING_STEEL_MATERIAL: &str = "assets/materials/WeatheringSteel.material.json";
/// The material files of a stone arch bridge's dressed stone: coursed
/// ashlar blocks of buff limestone for its walls, piers and parapets, and
/// the same a shade lighter for the ring of voussoirs round each opening.
pub const BRIDGE_STONE_MATERIAL: &str = "assets/materials/BridgeStone.material.json";
pub const BRIDGE_RING_STONE_MATERIAL: &str = "assets/materials/BridgeRingStone.material.json";

/// Units thick a deck's concrete slab is (about 30 cm): a little deeper
/// than the road's own buried surface (`roads::BURY`), so the road's
/// underside stays inside the deck instead of flickering through its soffit.
pub(crate) const SLAB: f64 = 0.86;
/// Units past the road's span (or what stands beside it) a deck reaches.
const EDGE: f64 = 1.3;
/// A parapet's thickness and height above the deck (about 1.05 m).
const PARAPET_THICK: f64 = 1.1;
pub(crate) const PARAPET_HEIGHT: f64 = 3.0;
/// A low edge beam's height where a barrier stands instead of a parapet.
const EDGE_BEAM: f64 = 0.9;
/// Units a deck runs past each end of its span onto the abutment.
const SEAT: f64 = 1.5;
/// Units an abutment reaches back into the fill, and below the ground.
const ABUTMENT_BACK: f64 = 3.0;
const ABUTMENT_BURY: f64 = 2.0;
/// The most units an abutment's wing walls reach past the deck.
const LONGEST_WING: f64 = 60.0;
/// Units a pier or tower reaches below the ground.
const PIER_BURY: f64 = 1.5;
/// The shortest pier worth standing: shorter, the deck needs none there.
const SHORTEST_PIER: f64 = 1.0;
/// A suspension bridge's anchorages stand this far past each end of the
/// span, on the ground beside the road, this long, this wide and this
/// high over the deck where the cables go in.
const ANCHOR_BACK: f64 = 14.0;
const ANCHOR_LONG: f64 = 12.0;
const ANCHOR_WIDE: f64 = 5.0;
const ANCHOR_RISE: f64 = 3.0;
/// A tower leg's footing: how far it spreads round the leg, and how high
/// it stands over the highest ground under it.
const FOOTING_SPREAD: f64 = 1.2;
const FOOTING_RISE: f64 = 2.0;
/// A truss stops this far short of each end of its span, on the
/// abutment's seat.
const TRUSS_SHORT: f64 = 1.0;

const DECK_CONCRETE: Color3 = Color3::new(0.66, 0.65, 0.62);
const PIER_CONCRETE: Color3 = Color3::new(0.6, 0.59, 0.56);
const STONE: Color3 = Color3::new(0.56, 0.53, 0.48);
const RING_STONE: Color3 = Color3::new(0.64, 0.61, 0.55);
const TRUSS_STEEL: Color3 = Color3::new(0.3, 0.36, 0.34);
const CABLE_STEEL: Color3 = Color3::new(0.22, 0.23, 0.25);

/// Units from the line to the outside of `path`'s bridge deck on each
/// side (right, left): past its span, or the barrier and streetlights
/// standing beside it, by [`EDGE`].
pub(crate) fn deck_half(path: &PathSettings, props: Option<&PropSettings>) -> [f64; 2] {
    let span = f64::from(path.span());
    [0, 1].map(|side| {
        let props = props.map_or(0.0, |p| crate::road_props::reach(path, p, side));
        span.max(props) + EDGE
    })
}

/// Lays the bridge of `kind` over the span `run` (frames along the road,
/// in order; `road` all of the road's), with abutments at its ends and
/// its piers off the roads `below` it, into `out`.
#[allow(clippy::too_many_arguments)]
pub(super) fn bridge(
    path: &PathSettings,
    kind: BridgeKind,
    props: Option<&PropSettings>,
    run: &[Frame],
    road: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    below: &[RoadBelow],
    out: &mut Vec<Piece>,
) {
    if run.len() < 2 {
        return;
    }
    if on_piles(path, kind, run, ground) {
        trestle::trestle(path, run, ground, out);
        return;
    }
    let half = deck_half(path, props);
    // Where a barrier stands, the deck's edge is a low beam, not a parapet.
    let barrier = [0, 1].map(|side| props.is_some_and(|p| p.barrier_on_side(side)));
    let top = top_of(path);
    let (start, end) = (run[0].along, run[run.len() - 1].along);
    let mut deck = vec![run[0].moved(-SEAT)];
    deck.extend_from_slice(run);
    deck.push(run[run.len() - 1].moved(SEAT));
    let span = Span {
        run,
        deck: &deck,
        half,
        top,
        start,
        end,
        below,
    };
    // (A suspension bridge whose towers can't stand clear of the roads
    // under it is a girder bridge, its piers moved or left out.)
    let kind = if kind == BridgeKind::Suspension
        && (end - start < 40.0 || suspension_towers(&span).is_none())
    {
        BridgeKind::Girder
    } else {
        kind
    };
    // A girder bridge's bridge seat (the top its abutments' bearings
    // stand on), for a panel wall abutment, and where its piers stand.
    let seated = match kind {
        BridgeKind::Girder => Some(girders::concrete(&span, ground, out)),
        BridgeKind::SteelGirder => Some(girders::steel(&span, ground, out)),
        BridgeKind::Viaduct => {
            viaduct(&span, ground, out);
            None
        }
        BridgeKind::Arch => {
            arch(&span, ground, out);
            None
        }
        BridgeKind::Truss => {
            truss(&span, ground, out);
            None
        }
        BridgeKind::Suspension => {
            suspension(&span, ground, out);
            None
        }
        // (Built as a trestle above, on_piles.)
        BridgeKind::Pilings => None,
    };
    if kind != BridgeKind::Arch {
        slab(&span, out);
        parapets(
            &span,
            barrier,
            Material::Concrete,
            DECK_CONCRETE,
            "BridgeParapets",
            out,
        );
    } else {
        parapets(
            &span,
            barrier,
            Material::Granite,
            STONE,
            "StoneParapets",
            out,
        );
    }
    for at_start in [true, false] {
        abutment(&span, at_start, seated.as_ref().map(|g| g.0), ground, out);
    }
    if let Some((_, piers)) = &seated {
        deck::details(path, &span, piers, road, out);
    }
    for piece in out.iter_mut() {
        if let Some(look) = photographed(piece) {
            piece.variant = look.to_owned();
        }
    }
}

/// Whether `path`'s span along `run` stands on a timber trestle: where
/// it's `Pilings`, and on a boardwalk (a `Planks` path) where it's a
/// `Girder` (the default) or too low anywhere for any other kind (its
/// spans may be as low as
/// [`Clearance::BOARDWALK`](crate::elevation::Clearance)).
fn on_piles(
    path: &PathSettings,
    kind: BridgeKind,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
) -> bool {
    if kind == BridgeKind::Pilings {
        return true;
    }
    if path.surface != crate::paths::Surface::Planks {
        return false;
    }
    let rise = f64::from(crate::elevation::BRIDGE_RISE);
    kind == BridgeKind::Girder
        || run
            .iter()
            .all(|f| ground_beside(ground, f, 0.0, 0.0).is_some_and(|g| f.at.y - g < rise))
}

/// The photographed look a bridge's piece is drawn with, where it has
/// one: its cast concrete, weathering steel girders, and an arch
/// bridge's dressed stone (the built-in Granite's polished grain read as
/// noise on a wall). The editor
/// writes these material files into a project once a road lays a bridge;
/// until then (or where one is missing) a piece keeps its plain
/// material.
fn photographed(piece: &Piece) -> Option<&'static str> {
    if piece.name == "SteelGirders" {
        Some(WEATHERING_STEEL_MATERIAL)
    } else if piece.name == "ArchRings" {
        Some(BRIDGE_RING_STONE_MATERIAL)
    } else if matches!(piece.name, "BridgeArches" | "StoneParapets") {
        Some(BRIDGE_STONE_MATERIAL)
    } else if piece.material == Material::Concrete && piece.name.starts_with("Bridge") {
        Some(BRIDGE_CONCRETE_MATERIAL)
    } else {
        None
    }
}

/// One bridge span's frames and sizes.
struct Span<'a> {
    /// The span's own frames, from where it leaves the fill to where it
    /// meets it again.
    run: &'a [Frame],
    /// The deck's: the span's, a seat longer at each end.
    deck: &'a [Frame],
    /// Units from the line to the deck's right and left edges.
    half: [f64; 2],
    /// The deck's top, above the line.
    top: f64,
    /// Units along the road the span starts and ends.
    start: f64,
    end: f64,
    /// The other roads under it, which its piers keep off.
    below: &'a [RoadBelow],
}

impl Span<'_> {
    fn length(&self) -> f64 {
        self.end - self.start
    }

    fn frame(&self, along: f64) -> Frame {
        frame_at(self.deck, along)
    }
}

/// Where a span `start` to `end` long needs supports so no stretch is
/// longer than `most`: the places between its ends.
fn supports(start: f64, end: f64, most: f64) -> Vec<f64> {
    let count = ((end - start) / most).ceil().max(1.0) as usize;
    (1..count)
        .map(|k| start + (end - start) * k as f64 / count as f64)
        .collect()
}

/// How far a pier's footing reaches along the road from where it stands
/// (a hammerhead's: half its column, its pedestal and its footing).
const PIER_REACH: f64 = 2.5 / METRES_PER_UNIT;

/// How far a blocked pier is tried along the road at a time.
const PIER_STEP: f64 = 1.0;

/// `at` (where `span`'s piers would stand) moved off the roads under it:
/// a pier on one (its footing across the deck, and [`PIER_REACH`] past
/// it, within one's [`keep`](RoadBelow::keep)) moves to the nearest
/// clear place under half the way to the piers either side, and one
/// with none is left out, so the span over that road is longer.
fn clear_of_roads(span: &Span, at: Vec<f64>) -> Vec<f64> {
    if span.below.is_empty() {
        return at;
    }
    let between = span.length() / (at.len() + 1) as f64;
    let steps = (between * 0.45 / PIER_STEP) as usize;
    at.into_iter()
        .filter_map(|a| {
            (0..=steps)
                .flat_map(|k| [a - k as f64 * PIER_STEP, a + k as f64 * PIER_STEP])
                .find(|&b| {
                    b > span.start + PIER_REACH
                        && b < span.end - PIER_REACH
                        && !on_road_below(span, b)
                })
        })
        .collect()
}

/// Whether a pier `along` the span would stand on a road under it.
fn on_road_below(span: &Span, along: f64) -> bool {
    let f = span.frame(along);
    let (r, l) = (span.half[0] + PIER_REACH, span.half[1] + PIER_REACH);
    let across = ((r + l) / 2.0).ceil().max(1.0) as usize;
    (0..=across).any(|i| {
        let x = -l + (r + l) * i as f64 / across as f64;
        [-PIER_REACH, 0.0, PIER_REACH].iter().any(|&y| {
            let p = f.point(x, 0.0) + f.way * y;
            let p = DVec2::new(p.x, p.z);
            span.below.iter().any(|road| road.reaches(p))
        })
    })
}

/// Where a suspension bridge's two towers stand along `span`: a fifth of
/// the way in from each end, or moved off the roads under it as piers are
/// ([`clear_of_roads`]); `None` when one can't be.
fn suspension_towers(span: &Span) -> Option<[f64; 2]> {
    let length = span.length();
    match clear_of_roads(
        span,
        vec![span.start + length * 0.2, span.start + length * 0.8],
    )[..]
    {
        [a, b] => Some([a, b]),
        _ => None,
    }
}

/// The longest stretch between `span`'s ends and its supports `at`.
fn longest(span: &Span, at: &[f64]) -> f64 {
    std::iter::once(span.start)
        .chain(at.iter().copied())
        .chain(std::iter::once(span.end))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .fold(0.0, f64::max)
}

/// The same section at every one of `frames`.
fn along(frames: &[Frame], section: &[DVec2]) -> Vec<Vec<DVec2>> {
    vec![section.to_vec(); frames.len()]
}

fn slab(span: &Span, out: &mut Vec<Piece>) {
    let section = rect(-span.half[1], span.half[0], span.top - SLAB, span.top);
    let body = loft(span.deck, &along(span.deck, &section), 0.0);
    put(
        out,
        piece("BridgeDeck", body, Material::Concrete, DECK_CONCRETE),
    );
}

/// A parapet (or, where a barrier stands, a low edge beam) along each
/// edge of the deck.
fn parapets(
    span: &Span,
    barrier: [bool; 2],
    material: Material,
    color: Color3,
    name: &'static str,
    out: &mut Vec<Piece>,
) {
    let top = span.top;
    for (side, (w, barrier)) in span.half.into_iter().zip(barrier).enumerate() {
        let section = if barrier {
            rect(w - 0.6, w, top - 0.2, top + EDGE_BEAM)
        } else {
            vec![
                DVec2::new(w - PARAPET_THICK, top - 0.2),
                DVec2::new(w, top - 0.2),
                DVec2::new(w, top + PARAPET_HEIGHT),
                DVec2::new(w - PARAPET_THICK + 0.3, top + PARAPET_HEIGHT),
                DVec2::new(w - PARAPET_THICK, top + PARAPET_HEIGHT - 0.3),
            ]
        };
        let section = if side == 1 {
            mirrored(&section)
        } else {
            section
        };
        let body = loft(span.deck, &along(span.deck, &section), 0.0);
        put(out, piece(name, body, material, color));
    }
}

/// Girders under the deck, `depth` deep, evenly across it.
fn girders(span: &Span, depth: f64, out: &mut Vec<Piece>) {
    let (left, right) = (-span.half[1] + 2.5, span.half[0] - 2.5);
    let count = (((right - left) / 7.0).round() as usize + 1).max(3);
    let bottom = span.top - SLAB;
    for k in 0..count {
        let x = left + (right - left) * k as f64 / (count - 1) as f64;
        for section in [
            rect(x - 0.4, x + 0.4, bottom - depth, bottom),
            rect(x - 1.0, x + 1.0, bottom - depth, bottom - depth + 0.5),
        ] {
            let body = loft(span.deck, &along(span.deck, &section), 0.0);
            put(
                out,
                piece("BridgeGirders", body, Material::Concrete, PIER_CONCRETE),
            );
        }
    }
}

/// A rectangle `half_x` across (along `right`) and `half_z` along
/// (along `way`) round `center`, as world X, Z: a pier's or a column's
/// plan.
fn plan_rect(center: DVec3, right: DVec3, way: DVec3, half_x: f64, half_z: f64) -> Vec<DVec2> {
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .into_iter()
        .map(|(a, b)| {
            let p = center + right * (a * half_x) + way * (b * half_z);
            DVec2::new(p.x, p.z)
        })
        .collect()
}

/// A concrete box deck on single tall columns with flared heads.
fn viaduct(span: &Span, ground: &impl Fn(DVec2) -> Option<f64>, out: &mut Vec<Piece>) {
    let at = clear_of_roads(span, supports(span.start, span.end, 110.0));
    let between = longest(span, &at);
    let depth = (between / 18.0).clamp(4.0, 9.0);
    let bottom = span.top - SLAB;
    let (r, l) = (span.half[0], span.half[1]);
    let middle = (r - l) / 2.0;
    let wide = (r + l) / 2.0;
    let section = vec![
        DVec2::new(middle - wide * 0.62, bottom),
        DVec2::new(middle + wide * 0.62, bottom),
        DVec2::new(middle + wide * 0.42, bottom - depth),
        DVec2::new(middle - wide * 0.42, bottom - depth),
    ];
    let body = loft(span.deck, &along(span.deck, &section), 0.0);
    put(
        out,
        piece("BridgeGirders", body, Material::Concrete, PIER_CONCRETE),
    );
    for &a in &at {
        let f = span.frame(a);
        let head_top = f.at.y + bottom - depth;
        let head = block(
            f.point(middle, bottom - depth - 1.5),
            f.right,
            [wide * 0.42, 1.5, 2.4],
        );
        put(
            out,
            piece("BridgePiers", head, Material::Concrete, PIER_CONCRETE),
        );
        let Some(g) = ground_beside(ground, &f, middle, 0.0) else {
            continue;
        };
        let column_top = head_top - 2.9;
        if column_top - g < SHORTEST_PIER {
            continue;
        }
        let c = f.point(middle, 0.0);
        let body = prism(
            &plan_rect(c, f.right, f.way, (wide * 0.25).max(2.5), 2.0),
            g - PIER_BURY,
            column_top,
        );
        put(
            out,
            piece("BridgePiers", body, Material::Concrete, PIER_CONCRETE),
        );
    }
}

/// Stone arches under walls of stone up to the road: as many arches as
/// keep each opening under about 14 m, on piers between them, springing
/// from the lowest ground under each.
fn arch(span: &Span, ground: &impl Fn(DVec2) -> Option<f64>, out: &mut Vec<Piece>) {
    const PITCH: f64 = 40.0;
    const CROWN_COVER: f64 = 2.5;
    let count = (span.length() / PITCH).ceil().max(1.0) as usize;
    let pitch = span.length() / count as f64;
    let pier = (pitch * 0.16).clamp(3.0, 8.0);
    // Its piers, off any road under it, between its ends.
    let piers = clear_of_roads(span, supports(span.start, span.end, pitch * 1.001));
    let ends: Vec<f64> = std::iter::once(span.start)
        .chain(piers)
        .chain(std::iter::once(span.end))
        .collect();
    // Each opening: its ends along the road, springing height and rise
    // (world), if it's tall enough to open.
    let mut openings: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (k, pair) in ends.windows(2).enumerate() {
        let a = pair[0] + if k > 0 { pier / 2.0 } else { 0.0 };
        let b = pair[1] - if k + 2 < ends.len() { pier / 2.0 } else { 0.0 };
        let lowest = (0..=8)
            .filter_map(|s| {
                let f = span.frame(a + (b - a) * s as f64 / 8.0);
                ground_beside(ground, &f, 0.0, 0.0)
            })
            .reduce(f64::min);
        let deck_low = (0..=8)
            .map(|s| span.frame(a + (b - a) * s as f64 / 8.0).at.y)
            .fold(f64::INFINITY, f64::min)
            + span.top
            - CROWN_COVER;
        // A half circle as high up as fits, on piers down to the ground;
        // flatter where the ground comes up close under the road.
        let half = (b - a) / 2.0;
        let spring = lowest.map_or(deck_low - half, |g| g.max(deck_low - half));
        let rise = (deck_low - spring).min(half);
        if rise >= 1.5 {
            openings.push((a, b, spring, rise));
        }
    }
    let soffit = |along: f64| -> Option<f64> {
        openings.iter().find_map(|&(a, b, spring, rise)| {
            let half = (b - a) / 2.0;
            let x = (along - (a + b) / 2.0) / half;
            (x.abs() <= 1.0).then(|| spring + rise * (1.0 - x * x).max(0.0).sqrt())
        })
    };
    let stops: Vec<f64> = openings
        .iter()
        .flat_map(|&(a, b, _, _)| [a - 0.01, a + 0.01, b - 0.01, b + 0.01])
        .collect();
    let frames = resample(
        span.deck,
        span.deck[0].along,
        span.deck[span.deck.len() - 1].along,
        0.5,
        &stops,
    );
    let (r, l) = (span.half[0], span.half[1]);
    let sections: Vec<Vec<DVec2>> = frames
        .iter()
        .map(|f| {
            let bottom = match soffit(f.along) {
                Some(y) => y - f.at.y,
                None => ground_beside(ground, f, 0.0, 0.0)
                    .map_or(span.top - SLAB * 3.0, |g| g - f.at.y - PIER_BURY),
            };
            rect(-l, r, bottom.min(span.top - SLAB), span.top)
        })
        .collect();
    put(
        out,
        piece(
            "BridgeArches",
            loft(&frames, &sections, 0.0),
            Material::Granite,
            STONE,
        ),
    );
    // A ring of wedge stones (voussoirs) round each opening, a little
    // proud of the walls, their joints pointing at the arch's middle, a
    // larger keystone at its crown; mortar behind their joints. Where
    // two arches spring from a pier, a projecting course (the impost).
    for &(a, b, spring, rise) in &openings {
        for side in [0.0, 1.0] {
            arch_ring(span, (a, b, spring, rise), side, out);
        }
    }
    for pair in openings.windows(2) {
        let (from, to) = (pair[0].1, pair[1].0);
        let spring = pair[0].2.max(pair[1].2);
        let middle = span.frame((from + to) / 2.0);
        let length = to - from + 2.0 * IMPOST_OVER;
        let center = middle.point((r - l) / 2.0, spring - IMPOST_DEEP / 2.0 - middle.at.y);
        let body = block(
            center,
            middle.right,
            [(r + l) / 2.0 + IMPOST_OUT, IMPOST_DEEP / 2.0, length / 2.0],
        );
        put(out, piece("ArchRings", body, Material::Granite, RING_STONE));
    }
}

/// Units an arch's voussoir is across, at its inner face (about 0.55 m).
const VOUSSOIR: f64 = 0.55 / 0.35;
/// Units deep (out from the opening) its voussoirs are.
const RING_DEEP: f64 = 1.6;
/// Units of mortar between two voussoirs (about 15 mm).
const VOUSSOIR_JOINT: f64 = 0.015 / 0.35;
/// Units the mortar behind the voussoirs stands back from their faces.
const MORTAR_BACK: f64 = 0.03;
/// Units the impost course is deep, and stands out past the wall and
/// past each arch's springing.
const IMPOST_DEEP: f64 = 0.9;
const IMPOST_OUT: f64 = 0.18;
const IMPOST_OVER: f64 = 0.3;
/// A light grey-beige lime mortar.
const MORTAR: Color3 = Color3::new(0.68, 0.65, 0.58);

/// The ring of voussoirs round one opening (`a` to `b` along the span,
/// springing at `spring`, `rise` high) on its right side (`side` 0) or
/// left (1), and the mortar behind its joints.
fn arch_ring(span: &Span, opening: (f64, f64, f64, f64), side: f64, out: &mut Vec<Piece>) {
    let (a, b, spring, rise) = opening;
    let (r, l) = (span.half[0], span.half[1]);
    let half = (b - a) / 2.0;
    let middle = (a + b) / 2.0;
    // Across the road: from inside the wall to a little proud of it.
    let (inner, outer) = if side == 0.0 {
        (r - 0.2, r + 0.25)
    } else {
        (-(l - 0.2), -(l + 0.25))
    };
    // The arch's inner curve, and the way out from its middle, at angle
    // `t` (0 at the far springing, PI at the near one).
    let curve = |t: f64| (middle + half * t.cos(), spring + rise * t.sin());
    let way = |t: f64| {
        let (x, y) = curve(t);
        DVec2::new(x - middle, y - spring).normalize_or(DVec2::Y)
    };
    let at = |along: f64, across: f64, y: f64| {
        let f = span.frame(along);
        f.point(across, y - f.at.y)
    };
    // How many voussoirs, an odd number so one is the keystone, by the
    // inner curve's length.
    let length = (0..32)
        .map(|k| {
            let (p, q) = (
                curve(PI * k as f64 / 32.0),
                curve(PI * (k + 1) as f64 / 32.0),
            );
            DVec2::new(q.0 - p.0, q.1 - p.1).length()
        })
        .sum::<f64>();
    let count = ((length / VOUSSOIR).round() as usize).max(5) | 1;
    // The keystone takes a third more of the curve than the others.
    let key = count / 2;
    let shares: Vec<f64> = (0..count)
        .map(|k| if k == key { 1.35 } else { 1.0 })
        .collect();
    let whole: f64 = shares.iter().sum();
    let mut stones = Body::default();
    let mut mortar = Body::default();
    let mut from = 0.0;
    for (k, share) in shares.iter().enumerate() {
        let to = from + PI * share / whole;
        // The joint's half width as an angle at the inner curve.
        let gap = VOUSSOIR_JOINT / 2.0 / length * PI;
        let deep = if k == key { RING_DEEP * 1.2 } else { RING_DEEP };
        let proud = if k == key { 0.05 } else { 0.0 };
        let stone = |t0: f64, t1: f64, deep: f64, inner: f64, outer: f64| {
            let end = |t: f64| {
                let (x, y) = curve(t);
                let out = way(t) * deep;
                [
                    at(x, inner, y),
                    at(x, outer, y),
                    at(x + out.x, outer, y + out.y),
                    at(x + out.x, inner, y + out.y),
                ]
            };
            hexahedron([end(t0), end(t1)])
        };
        let (near, far) = if side == 0.0 {
            (outer + proud, outer - MORTAR_BACK)
        } else {
            (outer - proud, outer + MORTAR_BACK)
        };
        add(&mut stones, stone(from + gap, to - gap, deep, inner, near));
        add(&mut mortar, stone(from, to, RING_DEEP - 0.05, inner, far));
        from = to;
    }
    put(
        out,
        piece("ArchRings", stones, Material::Granite, RING_STONE),
    );
    put(out, piece("ArchMortar", mortar, Material::Concrete, MORTAR));
}

/// A steel truss each side of the deck over each stretch between
/// concrete wall piers.
fn truss(span: &Span, ground: &impl Fn(DVec2) -> Option<f64>, out: &mut Vec<Piece>) {
    girders(span, 1.6, out);
    let at = clear_of_roads(span, supports(span.start, span.end, 160.0));
    let bottom = span.top - SLAB * 0.5;
    for &a in &at {
        let f = span.frame(a);
        let middle = (span.half[0] - span.half[1]) / 2.0;
        let wide = (span.half[0] + span.half[1]) / 2.0 + 1.5;
        let c = f.point(middle, 0.0);
        let Some(g) = ground_beside(ground, &f, middle, 0.0) else {
            continue;
        };
        let pier_top = f.at.y + span.top - SLAB - 1.6;
        if pier_top - g < SHORTEST_PIER {
            continue;
        }
        let body = prism(
            &plan_rect(c, f.right, f.way, wide, 1.8),
            g - PIER_BURY,
            pier_top,
        );
        put(
            out,
            piece("BridgePiers", body, Material::Concrete, PIER_CONCRETE),
        );
    }
    // Each truss bears on the abutment's seat at the span's ends, and on
    // a pier between.
    let ends: Vec<f64> = std::iter::once(span.start + TRUSS_SHORT)
        .chain(at.iter().copied())
        .chain(std::iter::once(span.end - TRUSS_SHORT))
        .collect();
    let steel = |body| piece("BridgeTruss", body, Material::Metal, TRUSS_STEEL);
    // Every truss of the bridge as high as its longest needs, so their
    // tops line up over the piers.
    let longest = ends.windows(2).map(|p| p[1] - p[0]).fold(0.0, f64::max);
    let height = (longest / 6.0).clamp(15.0, 26.0);
    for pair in ends.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = b - a;
        let panels = ((length / 11.0).round() as usize).max(4).div_ceil(2) * 2;
        let xs = [span.half[0] + 0.7, -(span.half[1] + 0.7)];
        let node = |i: usize, x: f64, up: bool| {
            let f = span.frame(a + length * i as f64 / panels as f64);
            f.point(x, bottom + if up { height } else { 0.0 })
        };
        for &x in &xs {
            for i in 0..panels {
                put(
                    out,
                    steel(member(node(i, x, false), node(i + 1, x, false), 1.1, 1.1)),
                );
            }
            for i in 1..panels - 1 {
                put(
                    out,
                    steel(member(node(i, x, true), node(i + 1, x, true), 1.1, 1.1)),
                );
            }
            // Sloped end posts, verticals, and diagonals falling to the
            // middle (a Pratt truss).
            put(
                out,
                steel(member(node(0, x, false), node(1, x, true), 1.1, 1.1)),
            );
            put(
                out,
                steel(member(
                    node(panels, x, false),
                    node(panels - 1, x, true),
                    1.1,
                    1.1,
                )),
            );
            for i in 1..panels {
                put(
                    out,
                    steel(member(node(i, x, false), node(i, x, true), 0.7, 0.7)),
                );
            }
            for i in 1..panels / 2 {
                put(
                    out,
                    steel(member(node(i, x, true), node(i + 1, x, false), 0.6, 0.6)),
                );
            }
            for i in panels / 2 + 1..panels {
                put(
                    out,
                    steel(member(node(i, x, true), node(i - 1, x, false), 0.6, 0.6)),
                );
            }
        }
        // Struts across the top, braced crosswise in every other panel.
        for i in 1..panels {
            put(
                out,
                steel(member(node(i, xs[0], true), node(i, xs[1], true), 0.6, 0.8)),
            );
        }
        for i in (1..panels - 1).step_by(2) {
            put(
                out,
                steel(member(
                    node(i, xs[0], true),
                    node(i + 1, xs[1], true),
                    0.4,
                    0.4,
                )),
            );
            put(
                out,
                steel(member(
                    node(i, xs[1], true),
                    node(i + 1, xs[0], true),
                    0.4,
                    0.4,
                )),
            );
        }
    }
}

/// Two towers a fifth of the way in from each end, a cable each side
/// over their tops sagging across the main span, and hangers down to the
/// deck's edge girders.
fn suspension(span: &Span, ground: &impl Fn(DVec2) -> Option<f64>, out: &mut Vec<Piece>) {
    let (r, l) = (span.half[0], span.half[1]);
    for side in 0..2 {
        let w = span.half[side];
        let girder = rect(w - 0.2, w + 1.4, span.top - 3.2, span.top - 0.2);
        let girder = if side == 1 { mirrored(&girder) } else { girder };
        let body = loft(span.deck, &along(span.deck, &girder), 0.0);
        put(
            out,
            piece("BridgeGirders", body, Material::Concrete, PIER_CONCRETE),
        );
    }
    let Some(towers) = suspension_towers(span) else {
        return;
    };
    let main = towers[1] - towers[0];
    let height = (main / 7.0).clamp(20.0, 160.0);
    let xs = [r + 2.8, -(l + 2.8)];
    let concrete = |body| piece("BridgeTowers", body, Material::Concrete, PIER_CONCRETE);
    for &a in &towers {
        let f = span.frame(a);
        let top = f.at.y + span.top + height;
        for &x in &xs {
            // The ground under the leg's footing, lowest and highest, so
            // no corner of it hangs over the slope.
            let (wide, long) = (1.3 + FOOTING_SPREAD, 1.6 + FOOTING_SPREAD);
            let under: Vec<f64> = [-1.0, 0.0, 1.0]
                .iter()
                .flat_map(|&u| [-1.0, 0.0, 1.0].map(|v| (u, v)))
                .filter_map(|(u, v)| ground_beside(ground, &f, x + u * wide, v * long))
                .collect();
            let c = f.point(x, 0.0);
            let (low, high) = under
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), &g| (a.min(g), b.max(g)));
            let foot = if under.is_empty() {
                f.at.y - 30.0
            } else {
                low - PIER_BURY
            };
            put(
                out,
                concrete(prism(&plan_rect(c, f.right, f.way, 1.3, 1.6), foot, top)),
            );
            if !under.is_empty() {
                let footing = plan_rect(c, f.right, f.way, wide, long);
                let crown = (high + FOOTING_RISE).min(f.at.y + span.top - 5.0);
                if crown > foot {
                    put(out, concrete(prism(&footing, foot, crown)));
                }
            }
        }
        let middle = (xs[0] + xs[1]) / 2.0;
        let reach = (xs[0] - xs[1]) / 2.0;
        for y in [
            span.top - 4.5,
            span.top + height * 0.55,
            span.top + height - 1.5,
        ] {
            put(
                out,
                concrete(block(f.point(middle, y), f.right, [reach, 1.0, 1.2])),
            );
        }
    }
    // The cables: straight down to anchorages at the ends, a parabola
    // between the towers.
    let low = span.top + 3.5;
    // Down each side span to its anchorage, past the span's end.
    let anchor_y = span.top + ANCHOR_RISE;
    let (first, last) = (span.start - ANCHOR_BACK, span.end + ANCHOR_BACK);
    let cable_y = |along: f64| -> f64 {
        let peak = span.top + height - 1.0;
        if along <= towers[0] {
            let t = (along - first) / (towers[0] - first);
            anchor_y + (peak - anchor_y) * t
        } else if along >= towers[1] {
            let t = (last - along) / (last - towers[1]);
            anchor_y + (peak - anchor_y) * t
        } else {
            let u = (along - (towers[0] + towers[1]) / 2.0) / (main / 2.0);
            low + (peak - low) * u * u
        }
    };
    let samples = resample(span.deck, span.start, span.end, 3.0, &towers);
    let steel = |body| piece("BridgeCables", body, Material::Metal, CABLE_STEEL);
    for &x in &xs {
        for pair in samples.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            put(
                out,
                steel(member(
                    a.point(x, cable_y(a.along)),
                    b.point(x, cable_y(b.along)),
                    0.9,
                    0.9,
                )),
            );
        }
        // On from each end of the deck into its anchorage.
        let (start, end) = (span.frame(span.start), span.frame(span.end));
        for (f, by, at) in [
            (start, -ANCHOR_BACK, span.start),
            (end, ANCHOR_BACK, span.end),
        ] {
            put(
                out,
                steel(member(
                    f.point(x, cable_y(at)),
                    f.moved(by).point(x, anchor_y),
                    0.9,
                    0.9,
                )),
            );
        }
        let deck_x = if x > 0.0 { r + 0.6 } else { -(l + 0.6) };
        let mut along = span.start + 5.0;
        while along < span.end - 4.0 {
            if towers.iter().all(|t| (along - t).abs() > 3.0) {
                let f = span.frame(along);
                let y = cable_y(along);
                if y - span.top > 2.0 {
                    put(
                        out,
                        steel(member(
                            f.point(x, y),
                            f.point(deck_x, span.top - 0.4),
                            0.18,
                            0.18,
                        )),
                    );
                }
            }
            along += 5.0;
        }
    }
    // An anchorage beside the road past each end, where the cables go
    // into the ground: a block from under the ground up over the deck,
    // sunk into the hillside.
    let anchorage = |out: &mut Vec<Piece>, f: Frame, x: f64| {
        let c = f.point(x, 0.0);
        let half = [ANCHOR_WIDE / 2.0, ANCHOR_LONG / 2.0];
        let low = [-1.0, 1.0]
            .iter()
            .flat_map(|&u| [-1.0, 1.0].map(|v| (u, v)))
            .filter_map(|(u, v)| ground_beside(ground, &f, x + u * half[0], v * half[1]))
            .fold(f64::MAX, f64::min);
        let foot = if low == f64::MAX {
            f.at.y - 6.0
        } else {
            low - ABUTMENT_BURY
        };
        let top = f.at.y + anchor_y + 1.0;
        put(
            out,
            concrete(prism(
                &plan_rect(c, f.right, f.way, half[0], half[1]),
                foot,
                top,
            )),
        );
    };
    let start = span.frame(span.start);
    let end = span.frame(span.end);
    for &x in &xs {
        // Out past the deck's edge, clear of the road.
        let x = x + x.signum() * (ANCHOR_WIDE / 2.0 - 1.0);
        anchorage(out, start.moved(-ANCHOR_BACK), x);
        anchorage(out, end.moved(ANCHOR_BACK), x);
    }
}

/// The abutment where the span starts (`at_start`) or ends: a concrete
/// wall across the road down from the deck to under the ground, its wing
/// walls sloping down each side as the fill's sides do, reaching back
/// into the fill.
fn abutment(
    span: &Span,
    at_start: bool,
    seat: Option<f64>,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let end = if at_start {
        span.run[0]
    } else {
        span.run[span.run.len() - 1]
    };
    let Some(g) = ground_beside(ground, &end, 0.0, 0.0) else {
        return;
    };
    let top = span.top;
    let drop = (end.at.y + top - g).max(1.0);
    let wing = (SKIRT_RUN as f64 * drop).min(LONGEST_WING);
    let (r, l) = (span.half[0], span.half[1]);
    let towards = if at_start { 1.0 } else { -1.0 };
    // A panel wall stands a little into the span, down to the ground
    // there (lower, where the ground falls away under the span).
    let face =
        seat.and_then(|_| ground_beside(ground, &end.moved(towards * abutments::REACH), 0.0, 0.0));
    let deepest = face.map_or(drop, |g| drop.max(end.at.y + top - g));
    let bottom = top - deepest - ABUTMENT_BURY;
    let section = vec![
        DVec2::new(-l, top),
        DVec2::new(r, top),
        DVec2::new(r + wing, top - drop),
        DVec2::new(r + wing, bottom),
        DVec2::new(-(l + wing), bottom),
        DVec2::new(-(l + wing), top - drop),
    ];
    if let Some(seat) = seat {
        abutments::mse(&end, towards, &section, seat, ground, out);
        return;
    }
    let (back, front) = if at_start {
        (end.moved(-ABUTMENT_BACK), end.moved(0.6))
    } else {
        (end.moved(-0.6), end.moved(ABUTMENT_BACK))
    };
    let frames = [back, front];
    let body = loft(&frames, &along(&frames, &section), 0.0);
    put(
        out,
        piece("BridgeAbutments", body, Material::Concrete, PIER_CONCRETE),
    );
}
