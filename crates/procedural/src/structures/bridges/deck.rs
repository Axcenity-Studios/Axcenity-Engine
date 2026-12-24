//! A girder bridge deck's details (Paul's road reference, bridge deck
//! details): toothed steel expansion joints across the road where the
//! deck meets the approach slabs and over each pier, drains (scuppers)
//! along the gutters with their downspouts under the deck, and at each
//! end a concrete approach slab on the fill whose far edge stands a
//! little proud of the road, as one does once the fill has settled.
//!
//! Sizes are given in metres and turned into units ([`M`] units a metre).

use axcenity_core::{Color3, Material};
use glam::DVec2;

use super::super::shapes::{Frame, cylinder, frame_at, loft, rect, resample};
use super::super::{piece, put};
use super::{PARAPET_THICK, SEAT, SLAB, Span};
use crate::paths::{PathSettings, SURFACE_RISE};
use crate::roads::Piece;

/// Units a metre (a unit is 0.35 m).
const M: f64 = 1.0 / 0.35;

/// A finger joint: each side's steel plate (how far along from the gap
/// it reaches), its fingers' width and pitch across the road, how far
/// they reach past the gap's middle into the other side's, the gap
/// between their tips and the other plate, and the plates' thickness.
const JOINT_PLATE: f64 = 0.3 * M;
const FINGER_WIDE: f64 = 0.04 * M;
const FINGER_PITCH: f64 = 0.1 * M;
const FINGER_REACH: f64 = 0.06 * M;
const FINGER_GAP: f64 = 0.02 * M;
const JOINT_THICK: f64 = 0.025 * M;
/// How far the joint's top stands over the road's surface.
const JOINT_PROUD: f64 = 0.004 * M;

/// Drains about every 6 m along each gutter, against the parapet, clear of
/// the edge line: a grate this big (across, along), bars this
/// wide and this far apart, and a downspout this wide reaching this far
/// under the deck.
const DRAIN_EVERY: f64 = 6.0 * M;
const GRATE: [f64; 2] = [0.16 * M, 0.5 * M];
const GRATE_BAR: f64 = 0.025 * M;
const GRATE_BAR_EVERY: f64 = 0.06 * M;
const DOWNSPOUT: f64 = 0.16 * M;
const DOWNSPOUT_LONG: f64 = 1.6 * M;
/// Where a downspout drops, in from the deck's edge (outside the outer
/// girder's flange).
const DOWNSPOUT_IN: f64 = 0.24 * M;

/// An approach slab: how long it is, how far its top stands over the road
/// (under the paint), and at its far edge the sealed joint to the road,
/// how wide (level with the slab: a proud lip read as a black step).
const APPROACH_LONG: f64 = 6.0 * M;
const APPROACH_RISE: f64 = 0.004 * M;
const SEALED_JOINT: f64 = 0.02 * M;

/// The approach slabs' traffic-worn concrete, the joints' steel, the
/// seals' rubber and the drains' cast iron.
const APPROACH_CONCRETE: Color3 = Color3::new(0.55, 0.54, 0.51);
const JOINT_STEEL: Color3 = Color3::new(0.29, 0.29, 0.3);
const SEAL_RUBBER: Color3 = Color3::new(0.05, 0.05, 0.055);
const CAST_IRON: Color3 = Color3::new(0.16, 0.16, 0.17);
/// The poured sealant in the joint at an approach slab's far edge: dark,
/// but lighter than the finger joints' rubber, as dust greys it.
const JOINT_SEALANT: Color3 = Color3::new(0.2, 0.2, 0.2);

/// Lays the details of the girder bridge `span` of `path`, whose piers
/// stand at `piers` (units along the road), reading the road's frames
/// past the span from `road`.
pub(super) fn details(
    path: &PathSettings,
    span: &Span,
    piers: &[f64],
    road: &[Frame],
    out: &mut Vec<Piece>,
) {
    let surface = span.top
        + if path.builds() {
            f64::from(SURFACE_RISE)
        } else {
            0.0
        };
    // Across the deck between its parapets (or edge beams).
    let across = [span.half[0] - PARAPET_THICK, span.half[1] - PARAPET_THICK];
    let (start, end) = (span.start - SEAT, span.end + SEAT);
    for at in std::iter::once(start)
        .chain(piers.iter().copied())
        .chain(std::iter::once(end))
    {
        joint(span, at, across, surface, out);
    }
    drains(span, across, surface, out);
    let paved = f64::from(path.width) / 2.0;
    approach(road, start, -1.0, paved, surface, out);
    approach(road, end, 1.0, paved, surface, out);
}

/// A finger joint across the deck at `at`.
fn joint(span: &Span, at: f64, across: [f64; 2], surface: f64, out: &mut Vec<Piece>) {
    let steel = |body| piece("DeckJoints", body, Material::Metal, JOINT_STEEL);
    let top = surface + JOINT_PROUD;
    let bottom = top - JOINT_THICK;
    let (left, right) = (-across[1], across[0]);
    let lofted = |from: f64, to: f64, section: Vec<DVec2>| {
        let frames = resample(span.deck, at + from, at + to, 1.0, &[]);
        let sections = vec![section; frames.len()];
        loft(&frames, &sections, 0.0)
    };
    // Each side's plate, out from its fingers' roots.
    let root = FINGER_REACH + FINGER_GAP;
    for (from, to) in [(-root - JOINT_PLATE, -root), (root, root + JOINT_PLATE)] {
        put(out, steel(lofted(from, to, rect(left, right, bottom, top))));
    }
    // The fingers, each side's between the other's, each reaching past
    // the gap's middle.
    let count = ((right - left) / FINGER_PITCH).floor() as i64;
    for k in 0..count {
        for (shift, from, to) in [
            (0.0, -root, FINGER_REACH),
            (FINGER_PITCH / 2.0, -FINGER_REACH, root),
        ] {
            let x = left + FINGER_PITCH * k as f64 + shift + (FINGER_PITCH - FINGER_WIDE) / 4.0;
            if x + FINGER_WIDE > right {
                continue;
            }
            put(
                out,
                steel(lofted(from, to, rect(x, x + FINGER_WIDE, bottom, top))),
            );
        }
    }
    // The seal over the road's surface under the fingers, dark between
    // them.
    put(
        out,
        piece(
            "DeckJointSeals",
            lofted(
                -root,
                root,
                rect(left, right, surface + 0.002, surface + 0.005),
            ),
            Material::Rubber,
            SEAL_RUBBER,
        ),
    );
}

/// Drains along each gutter, each a grate on the road with a downspout
/// under the deck.
fn drains(span: &Span, across: [f64; 2], surface: f64, out: &mut Vec<Piece>) {
    let iron = |body| piece("DeckDrains", body, Material::Metal, CAST_IRON);
    let length = span.end - span.start;
    let count = (length / DRAIN_EVERY).floor() as usize;
    if count == 0 {
        return;
    }
    for k in 0..count {
        let at = span.start + length * (k as f64 + 0.5) / count as f64;
        for side in [1.0, -1.0] {
            let reach = if side > 0.0 { across[0] } else { across[1] };
            let x = side * (reach - GRATE[0] / 2.0 - GRATE_BAR - 0.01 * M);
            let (from, to) = (at - GRATE[1] / 2.0, at + GRATE[1] / 2.0);
            let frames = resample(span.deck, from, to, 1.0, &[]);
            let sections = |section: Vec<DVec2>| vec![section; frames.len()];
            // The dark pocket under the grate, then its bars across the
            // road.
            let (l, r) = (x - GRATE[0] / 2.0, x + GRATE[0] / 2.0);
            put(
                out,
                piece(
                    "DeckDrainPockets",
                    loft(
                        &frames,
                        &sections(rect(l, r, surface + 0.002, surface + 0.004)),
                        0.0,
                    ),
                    Material::Rubber,
                    SEAL_RUBBER,
                ),
            );
            let bars = (GRATE[1] / GRATE_BAR_EVERY).floor() as usize;
            let first = from + (GRATE[1] - (bars as f64 - 1.0) * GRATE_BAR_EVERY - GRATE_BAR) / 2.0;
            for b in 0..bars {
                let a = first + b as f64 * GRATE_BAR_EVERY;
                let frames = resample(span.deck, a, a + GRATE_BAR, 1.0, &[]);
                let bar = vec![rect(l, r, surface + 0.004, surface + 0.012); frames.len()];
                put(out, iron(loft(&frames, &bar, 0.0)));
            }
            // Its frame round the grate.
            let rim = |a: f64, b: f64, l: f64, r: f64| {
                let frames = resample(span.deck, a, b, 1.0, &[]);
                let rim = vec![rect(l, r, surface, surface + 0.012); frames.len()];
                loft(&frames, &rim, 0.0)
            };
            let (outer_l, outer_r) = (l - GRATE_BAR, r + GRATE_BAR);
            for body in [
                rim(from - GRATE_BAR, from, outer_l, outer_r),
                rim(to, to + GRATE_BAR, outer_l, outer_r),
                rim(from, to, outer_l, l),
                rim(from, to, r, outer_r),
            ] {
                put(out, iron(body));
            }
            // The downspout, down from under the deck outside the outer
            // girder.
            let edge = if side > 0.0 {
                span.half[0]
            } else {
                span.half[1]
            };
            let f = frame_at(span.deck, at);
            let p = f.point(side * (edge - DOWNSPOUT_IN), 0.0);
            let under = f.at.y + span.top - SLAB;
            put(
                out,
                iron(cylinder(
                    DVec2::new(p.x, p.z),
                    DOWNSPOUT / 2.0,
                    under - DOWNSPOUT_LONG,
                    under + 0.02,
                )),
            );
        }
    }
}

/// An approach slab on the fill from the deck's end `from` (units along
/// the road) `way` (-1 back, +1 on), `paved` units each side of the line,
/// ending at a sealed joint to the road level with it.
fn approach(road: &[Frame], from: f64, way: f64, paved: f64, surface: f64, out: &mut Vec<Piece>) {
    let concrete = |body| piece("ApproachSlabs", body, Material::Concrete, APPROACH_CONCRETE);
    let lofted = |a: f64, b: f64, top: f64| {
        let (a, b) = (from + way * a, from + way * b);
        let frames = resample(road, a.min(b), a.max(b), 3.0, &[]);
        let sections = vec![rect(-paved, paved, surface - 0.3 * M, top); frames.len()];
        loft(&frames, &sections, 0.0)
    };
    let far = APPROACH_LONG - SEALED_JOINT;
    let top = surface + APPROACH_RISE;
    put(out, concrete(lofted(0.0, far, top)));
    put(
        out,
        piece(
            "ApproachJointSeals",
            lofted(far, APPROACH_LONG, top),
            Material::Rubber,
            JOINT_SEALANT,
        ),
    );
}
