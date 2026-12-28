//! Highway bridge girders and piers, sized as real ones are (Paul's road
//! reference, 2026-12-24): prestressed concrete bulb-tee girders on a
//! bent of round columns, and steel plate girders with stiffeners, splice
//! plates and cross frames on hammerhead piers. Every girder rests on
//! elastomeric bearing pads on concrete seats, and every column stands on
//! a stepped pedestal over a footing.
//!
//! Sizes are given in metres and turned into units ([`M`] units a metre).

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::super::shapes::{Frame, block, cylinder, loft, member, prism, resample};
use super::super::{ground_beside, piece, put};
use super::{
    PIER_BURY, PIER_CONCRETE, SHORTEST_PIER, SLAB, Span, along, clear_of_roads, longest, supports,
};
use crate::roads::Piece;

/// Units a metre (a unit is 0.35 m).
const M: f64 = 1.0 / 0.35;

/// A prestressed bulb-tee girder (the AASHTO/PCI BT family): its top
/// flange's width and edge, the taper under it down to the web, the web's
/// thickness, the bottom bulb's width and depth and the taper up from it.
const BT_TOP: f64 = 1.07 * M;
const BT_TOP_EDGE: f64 = 0.09 * M;
const BT_TOP_TAPER: f64 = 0.11 * M;
const BT_WEB: f64 = 0.155 * M;
const BT_BULB: f64 = 0.66 * M;
const BT_BULB_DEEP: f64 = 0.14 * M;
const BT_BULB_TAPER: f64 = 0.15 * M;
/// Its depth, about a twentieth of its span, from 1.4 m (BT-54) to 1.8 m
/// (BT-72).
const BT_SHALLOWEST: f64 = 1.37 * M;
const BT_DEEPEST: f64 = 1.83 * M;
/// Concrete girders about 2.6 m apart across the deck, with this much
/// deck past the outer ones.
const CONCRETE_SPACING: f64 = 2.6 * M;
const OVERHANG: f64 = 1.0 * M;
/// Supports at most this far apart under concrete girders (16 m), and
/// steel ones (25 m).
const CONCRETE_SPAN: f64 = 45.0;
const STEEL_SPAN: f64 = 70.0;

/// A steel plate girder: its flanges' width and thickness, the web's
/// thickness, the stiffeners' spacing and thickness, and splice plates
/// about every 13 m, this long. Its depth is about a twenty-fifth of its
/// span, 1.2 to 3 m.
const PLATE_FLANGE: f64 = 0.45 * M;
const PLATE_FLANGE_THICK: f64 = 0.04 * M;
const PLATE_WEB: f64 = 0.02 * M;
const STIFFENER_EVERY: f64 = 1.8 * M;
const STIFFENER_THICK: f64 = 0.02 * M;
const SPLICE_EVERY: f64 = 13.0 * M;
const SPLICE_LONG: f64 = 0.7 * M;
const SPLICE_THICK: f64 = 0.025 * M;
const PLATE_SHALLOWEST: f64 = 1.2 * M;
const PLATE_DEEPEST: f64 = 3.0 * M;
/// Steel girders about 3 m apart, braced by cross frames about every 7.5
/// m.
const STEEL_SPACING: f64 = 3.0 * M;
const CROSS_FRAME_EVERY: f64 = 7.5 * M;

/// A girder's end stops this far short of a pier's middle, so the two
/// spans' ends meet over its cap with a gap.
const END_GAP: f64 = 0.15 * M;
/// An elastomeric bearing pad (plan across and along, thickness) on a
/// concrete seat (plan across and along, height) under each girder end.
const PAD: [f64; 3] = [0.6 * M, 0.45 * M, 0.08 * M];
const SEAT: [f64; 3] = [0.9 * M, 0.8 * M, 0.2 * M];

/// A multi-column bent's cap: its depth and its width along the road; its
/// round columns' diameter, about 6 m apart.
const CAP_DEEP: f64 = 1.2 * M;
const CAP_WIDE: f64 = 1.4 * M;
const CAP_CHAMFER: f64 = 0.15 * M;
const COLUMN: f64 = 1.2 * M;
const COLUMN_EVERY: f64 = 6.0 * M;
/// A hammerhead pier: its column across and along the road (corners cut
/// by the chamfer), and its cap's depth at the column and at its tips.
const HAMMER_COLUMN: [f64; 2] = [2.0 * M, 1.5 * M];
const HAMMER_CHAMFER: f64 = 0.2 * M;
const HAMMER_ROOT: f64 = 2.2 * M;
const HAMMER_TIP: f64 = 1.0 * M;
/// A column's pedestal (wider than the column by this much each way,
/// standing this high over the highest ground under it) on a footing
/// wider still, its top just over the lowest.
const PEDESTAL_PAST: f64 = 0.3 * M;
const PEDESTAL_RISE: f64 = 0.5 * M;
const FOOTING_PAST: f64 = 0.8 * M;
const FOOTING_RISE: f64 = 0.1 * M;

/// Weathering steel's brown, and the pads' black rubber.
const WEATHERING_STEEL: Color3 = Color3::new(0.36, 0.23, 0.15);
const PAD_RUBBER: Color3 = Color3::new(0.07, 0.07, 0.075);

/// A concrete deck on prestressed bulb-tee girders, on bents of round
/// columns about 16 m apart. Returns the top of the seats' footing at
/// the ends (above the line), where an abutment's bridge seat stands,
/// and where its bents stand (units along the road).
pub(super) fn concrete(
    span: &Span,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) -> (f64, Vec<f64>) {
    let at = clear_of_roads(span, supports(span.start, span.end, CONCRETE_SPAN));
    let between = longest(span, &at);
    let depth = (between / 20.0).clamp(BT_SHALLOWEST, BT_DEEPEST);
    let lines = girder_lines(span, CONCRETE_SPACING);
    let bottom = span.top - SLAB;
    for (from, to) in stretches(span, &at) {
        let frames = resample(span.deck, from, to, 6.0, &[]);
        for &x in &lines {
            for section in bulb_tee(x, bottom, depth) {
                let body = loft(&frames, &along(&frames, &section), 0.0);
                put(
                    out,
                    piece("BridgeGirders", body, Material::Concrete, PIER_CONCRETE),
                );
            }
        }
    }
    let seat_top = bottom - depth - PAD[2];
    bearings(span, &at, &lines, seat_top, out);
    for &a in &at {
        bent(span, &span.frame(a), seat_top - SEAT[2], ground, out);
    }
    (seat_top - SEAT[2], at)
}

/// A concrete deck on steel plate girders, braced by cross frames, on
/// hammerhead piers about 25 m apart. Returns the abutments' bridge seat
/// top and where its piers stand, as [`concrete`] does.
pub(super) fn steel(
    span: &Span,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) -> (f64, Vec<f64>) {
    let at = clear_of_roads(span, supports(span.start, span.end, STEEL_SPAN));
    let between = longest(span, &at);
    let depth = (between / 25.0).clamp(PLATE_SHALLOWEST, PLATE_DEEPEST);
    let lines = girder_lines(span, STEEL_SPACING);
    let bottom = span.top - SLAB;
    let low = bottom - depth;
    let steel = |body| piece("SteelGirders", body, Material::Metal, WEATHERING_STEEL);
    for (from, to) in stretches(span, &at) {
        let frames = resample(span.deck, from, to, 6.0, &[]);
        for &x in &lines {
            for section in plate_girder(x, bottom, depth) {
                put(out, steel(loft(&frames, &along(&frames, &section), 0.0)));
            }
        }
        // Stiffeners each side of every web, splice plates where the
        // girder's lengths are bolted together, cross frames between
        // neighbours.
        let web_high = depth - 2.0 * PLATE_FLANGE_THICK;
        let out_by = (PLATE_FLANGE - PLATE_WEB) / 4.0;
        let mut s = from + STIFFENER_EVERY / 2.0;
        while s < to {
            let f = span.frame(s);
            for &x in &lines {
                for side in [-1.0, 1.0] {
                    let c = f.point(x + side * (PLATE_WEB / 2.0 + out_by), low + depth / 2.0);
                    put(
                        out,
                        steel(block(
                            c,
                            f.right,
                            [out_by, web_high / 2.0, STIFFENER_THICK / 2.0],
                        )),
                    );
                }
            }
            s += STIFFENER_EVERY;
        }
        let splices = ((to - from) / SPLICE_EVERY).floor() as usize;
        for k in 1..=splices {
            let f = span.frame(from + (to - from) * k as f64 / (splices + 1) as f64);
            for &x in &lines {
                for side in [-1.0, 1.0] {
                    let c = f.point(
                        x + side * (PLATE_WEB + SPLICE_THICK) / 2.0,
                        low + depth / 2.0,
                    );
                    let half = [SPLICE_THICK / 2.0, web_high * 0.4, SPLICE_LONG / 2.0];
                    put(out, steel(block(c, f.right, half)));
                }
                for y in [bottom - PLATE_FLANGE_THICK, low + PLATE_FLANGE_THICK] {
                    let outside = if y > low + depth / 2.0 { 1.0 } else { -1.0 };
                    let c = f.point(x, y + outside * (PLATE_FLANGE_THICK + SPLICE_THICK) / 2.0);
                    let half = [PLATE_FLANGE / 2.0, SPLICE_THICK / 2.0, SPLICE_LONG / 2.0];
                    put(out, steel(block(c, f.right, half)));
                }
            }
        }
        let frames_across = ((to - from) / CROSS_FRAME_EVERY).floor() as usize;
        for k in 1..=frames_across {
            let f = span.frame(from + (to - from) * k as f64 / (frames_across + 1) as f64);
            for pair in lines.windows(2) {
                let (a, b) = (pair[0] + PLATE_FLANGE / 2.0, pair[1] - PLATE_FLANGE / 2.0);
                let (top, base) = (bottom - 0.3 * M, low + 0.2 * M);
                for (p, q) in [
                    ((a, top), (b, base)),
                    ((a, base), (b, top)),
                    ((a, base), (b, base)),
                ] {
                    let body = member(f.point(p.0, p.1), f.point(q.0, q.1), 0.1 * M, 0.1 * M);
                    put(out, steel(body));
                }
            }
        }
    }
    let seat_top = low - PAD[2];
    bearings(span, &at, &lines, seat_top, out);
    for &a in &at {
        hammerhead(
            span,
            &span.frame(a),
            &lines,
            seat_top - SEAT[2],
            ground,
            out,
        );
    }
    (seat_top - SEAT[2], at)
}

/// Where the girders run across the deck: evenly, about `spacing` apart,
/// with [`OVERHANG`] of deck past the outer ones.
fn girder_lines(span: &Span, spacing: f64) -> Vec<f64> {
    let (left, right) = (-span.half[1] + OVERHANG, span.half[0] - OVERHANG);
    let count = (((right - left) / spacing).round() as usize + 1).max(3);
    (0..count)
        .map(|k| left + (right - left) * k as f64 / (count - 1) as f64)
        .collect()
}

/// Each girder's length along the road: from the span's start to the
/// first support, between supports, and on to its end, each stopping a
/// little short of a support's middle.
fn stretches(span: &Span, at: &[f64]) -> Vec<(f64, f64)> {
    let ends: Vec<f64> = std::iter::once(span.start)
        .chain(at.iter().copied())
        .chain(std::iter::once(span.end))
        .collect();
    ends.windows(2)
        .map(|w| {
            let from = if w[0] == span.start {
                w[0] + 0.3
            } else {
                w[0] + END_GAP
            };
            let to = if w[1] == span.end {
                w[1] - 0.3
            } else {
                w[1] - END_GAP
            };
            (from, to)
        })
        .filter(|(from, to)| to - from > 1.0)
        .collect()
}

/// A bulb-tee girder's cross-section `depth` deep under `bottom` (the
/// deck slab's underside) at `x`, as convex pieces: top flange, its
/// taper, web, the bulb's taper and the bulb.
fn bulb_tee(x: f64, bottom: f64, depth: f64) -> Vec<Vec<DVec2>> {
    let (top, web, bulb) = (BT_TOP / 2.0, BT_WEB / 2.0, BT_BULB / 2.0);
    let y1 = bottom - BT_TOP_EDGE;
    let y2 = y1 - BT_TOP_TAPER;
    let y5 = bottom - depth;
    let y4 = y5 + BT_BULB_DEEP;
    let y3 = y4 + BT_BULB_TAPER;
    let p = |px: f64, py: f64| DVec2::new(x + px, py);
    vec![
        vec![p(-top, y1), p(top, y1), p(top, bottom), p(-top, bottom)],
        vec![p(-web, y2), p(web, y2), p(top, y1), p(-top, y1)],
        vec![p(-web, y3), p(web, y3), p(web, y2), p(-web, y2)],
        vec![p(-bulb, y4), p(bulb, y4), p(web, y3), p(-web, y3)],
        vec![p(-bulb, y5), p(bulb, y5), p(bulb, y4), p(-bulb, y4)],
    ]
}

/// A plate girder's cross-section `depth` deep under `bottom` at `x`:
/// its top flange, web and bottom flange.
fn plate_girder(x: f64, bottom: f64, depth: f64) -> Vec<Vec<DVec2>> {
    let (flange, web) = (PLATE_FLANGE / 2.0, PLATE_WEB / 2.0);
    let low = bottom - depth;
    let rect = |l: f64, r: f64, b: f64, t: f64| {
        vec![
            DVec2::new(x + l, b),
            DVec2::new(x + r, b),
            DVec2::new(x + r, t),
            DVec2::new(x + l, t),
        ]
    };
    vec![
        rect(-flange, flange, bottom - PLATE_FLANGE_THICK, bottom),
        rect(
            -web,
            web,
            low + PLATE_FLANGE_THICK,
            bottom - PLATE_FLANGE_THICK,
        ),
        rect(-flange, flange, low, low + PLATE_FLANGE_THICK),
    ]
}

/// A bearing pad on a seat under each girder (at `lines`) at each end of
/// each of its lengths, the pads' bottoms at `seat_top` (over the line):
/// on the piers at `at` and the abutments at the span's ends.
fn bearings(span: &Span, at: &[f64], lines: &[f64], seat_top: f64, out: &mut Vec<Piece>) {
    let mut places: Vec<f64> = vec![span.start + 0.3 + PAD[1] / 2.0];
    for &a in at {
        places.push(a - END_GAP - PAD[1] / 2.0);
        places.push(a + END_GAP + PAD[1] / 2.0);
    }
    places.push(span.end - 0.3 - PAD[1] / 2.0);
    for along in places {
        let f = span.frame(along);
        for &x in lines {
            let pad = block(
                f.point(x, seat_top + PAD[2] / 2.0),
                f.right,
                [PAD[0] / 2.0, PAD[2] / 2.0, PAD[1] / 2.0],
            );
            put(
                out,
                piece("BridgeBearings", pad, Material::Rubber, PAD_RUBBER),
            );
            // Seats stand on pier caps; at the ends the abutment is under.
            if along > span.start + 1.0 && along < span.end - 1.0 {
                let seat = block(
                    f.point(x, seat_top - SEAT[2] / 2.0),
                    f.right,
                    [SEAT[0] / 2.0, SEAT[2] / 2.0, SEAT[1] / 2.0],
                );
                put(
                    out,
                    piece("BridgePiers", seat, Material::Concrete, PIER_CONCRETE),
                );
            }
        }
    }
}

/// A bent at `f`: a chamfered cap beam across the deck, its top at
/// `cap_top` (over the line), on round columns about 6 m apart, each on
/// a stepped pedestal.
fn bent(
    span: &Span,
    f: &Frame,
    cap_top: f64,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let (l, r) = (-span.half[1] + 0.3 * M, span.half[0] - 0.3 * M);
    let bottom = cap_top - CAP_DEEP;
    let c = CAP_CHAMFER;
    let section = vec![
        DVec2::new(l + c, bottom),
        DVec2::new(r - c, bottom),
        DVec2::new(r, bottom + c),
        DVec2::new(r, cap_top),
        DVec2::new(l, cap_top),
        DVec2::new(l, bottom + c),
    ];
    let frames = [f.moved(-CAP_WIDE / 2.0), f.moved(CAP_WIDE / 2.0)];
    put(
        out,
        piece(
            "BridgePiers",
            loft(&frames, &along(&frames, &section), 0.0),
            Material::Concrete,
            PIER_CONCRETE,
        ),
    );
    let (left, right) = (l + COLUMN, r - COLUMN);
    let count = (((right - left) / COLUMN_EVERY).round() as usize + 1).max(2);
    for k in 0..count {
        let x = left + (right - left) * k as f64 / (count - 1) as f64;
        let c = f.point(x, 0.0);
        let middle = DVec2::new(c.x, c.z);
        let half = COLUMN / 2.0 + PEDESTAL_PAST;
        column_on_pedestal(
            f,
            x,
            |bottom, top| cylinder(middle, COLUMN / 2.0, bottom, top),
            [half, half],
            f.at.y + bottom + 0.05,
            ground,
            out,
        );
    }
}

/// A hammerhead pier at `f`: one chamfered column under the deck's
/// middle flaring into a cap that reaches out under the outer girders
/// (`lines`), its top at `cap_top` (over the line).
fn hammerhead(
    span: &Span,
    f: &Frame,
    lines: &[f64],
    cap_top: f64,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let middle = (span.half[0] - span.half[1]) / 2.0;
    let (first, last) = (lines[0], lines[lines.len() - 1]);
    let (l, r) = (first - SEAT[0], last + SEAT[0]);
    let (cl, cr) = (
        middle - HAMMER_COLUMN[0] / 2.0,
        middle + HAMMER_COLUMN[0] / 2.0,
    );
    let root = cap_top - HAMMER_ROOT;
    let tip = cap_top - HAMMER_TIP;
    // Its two arms and the middle over the column, each convex.
    let pieces = [
        vec![
            DVec2::new(l, tip),
            DVec2::new(cl, root),
            DVec2::new(cl, cap_top),
            DVec2::new(l, cap_top),
        ],
        vec![
            DVec2::new(cl, root),
            DVec2::new(cr, root),
            DVec2::new(cr, cap_top),
            DVec2::new(cl, cap_top),
        ],
        vec![
            DVec2::new(cr, root),
            DVec2::new(r, tip),
            DVec2::new(r, cap_top),
            DVec2::new(cr, cap_top),
        ],
    ];
    let frames = [
        f.moved(-HAMMER_COLUMN[1] / 2.0),
        f.moved(HAMMER_COLUMN[1] / 2.0),
    ];
    for section in pieces {
        put(
            out,
            piece(
                "BridgePiers",
                loft(&frames, &along(&frames, &section), 0.0),
                Material::Concrete,
                PIER_CONCRETE,
            ),
        );
    }
    let [across, long] = HAMMER_COLUMN.map(|v| v / 2.0);
    let c = HAMMER_CHAMFER;
    let at = f.point(middle, 0.0);
    let corner = |x: f64, z: f64| {
        let p = at + f.right * x + f.way * z;
        DVec2::new(p.x, p.z)
    };
    let column = vec![
        corner(-across + c, -long),
        corner(across - c, -long),
        corner(across, -long + c),
        corner(across, long - c),
        corner(across - c, long),
        corner(-across + c, long),
        corner(-across, long - c),
        corner(-across, -long + c),
    ];
    column_on_pedestal(
        f,
        middle,
        |bottom, top| prism(&column, bottom, top),
        [across + PEDESTAL_PAST, long + PEDESTAL_PAST],
        f.at.y + root + 0.05,
        ground,
        out,
    );
}

/// A column (made by `column` from its bottom to its top) `x` units right of `f`'s point, up
/// to `top` (world height), on a pedestal `half` across and along over a
/// footing just over the ground: none where the ground is too near the
/// top or missing.
fn column_on_pedestal(
    f: &Frame,
    x: f64,
    column: impl Fn(f64, f64) -> Body,
    half: [f64; 2],
    top: f64,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let foot = [half[0] + FOOTING_PAST, half[1] + FOOTING_PAST];
    // The ground over the footing's corners and middle.
    let mut heights = Vec::new();
    for (a, b) in [
        (-1.0, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
        (-1.0, 1.0),
        (0.0, 0.0),
    ] {
        match ground_beside(ground, f, x + a * foot[0], b * foot[1]) {
            Some(g) => heights.push(g),
            None => return,
        }
    }
    let low = heights.iter().copied().fold(f64::MAX, f64::min);
    let high = heights.iter().copied().fold(f64::MIN, f64::max);
    // The footing's top just over the lowest ground (buried up a slope),
    // the pedestal up from it to over the highest.
    let footing_top = low + FOOTING_RISE;
    let pedestal_top = high + PEDESTAL_RISE;
    if top - pedestal_top < SHORTEST_PIER {
        return;
    }
    let concrete = |body| piece("BridgePiers", body, Material::Concrete, PIER_CONCRETE);
    let plan = |half: [f64; 2]| {
        let c = f.point(x, 0.0);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| {
                let p: DVec3 = c + f.right * (a * half[0]) + f.way * (b * half[1]);
                DVec2::new(p.x, p.z)
            })
            .to_vec()
    };
    put(
        out,
        concrete(prism(&plan(foot), low - PIER_BURY, footing_top)),
    );
    put(
        out,
        concrete(prism(&plan(half), footing_top - 0.05, pedestal_top)),
    );
    put(out, concrete(column(pedestal_top - 0.05, top)));
}
