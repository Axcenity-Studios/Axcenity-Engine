//! A timber trestle, as a boardwalk over a marsh or a footbridge over a
//! stream stands on: bents of two round timber piles about 2.4 m apart,
//! a doubled cap beam across each under the deck the boards lie on (it
//! stands for their stringers), a rim board down each side, and X
//! bracing between a bent's piles where they stand tall. It has no
//! abutments or parapets: the path's own boards and railing are its
//! deck and edges (`roads::boards`, `roads::railings`).
//!
//! Sizes are those of a park boardwalk built to the usual timber
//! practice (250 mm piles, a 2 by 10 cap doubled, a 2 by 10 rim, 2 by 6
//! braces), in units of 0.35 m.

use axcenity_core::{Color3, Material};
use glam::{DVec2, DVec3};

use super::super::shapes::{Frame, add, cylinder, frame_at, loft, member, rect};
use super::super::{ground_beside, piece, put};
use crate::paths::PathSettings;
use crate::roads::{BURY, Piece};

/// Units between a trestle's bents of piles (about 2.4 m), at most.
pub(crate) const BENT_PITCH: f64 = 2.4 / 0.35;
/// A pile's radius (250 mm across) and how far in from the deck's edge
/// its middle stands.
const PILE_RADIUS: f64 = 0.125 / 0.35;
const PILE_IN: f64 = 0.2 / 0.35;
/// Units a pile is driven below the ground (only its top few show).
const PILE_BURY: f64 = 1.5;
/// The cap beam on a bent's piles (two 2 by 10s side by side: 76 mm
/// along the path, 235 mm deep), reaching this far past the piles.
const CAP: (f64, f64) = (0.076 / 0.35, 0.235 / 0.35);
const CAP_PAST: f64 = 0.15 / 0.35;
/// A rim board down each side (a 2 by 10 on edge, 38 mm thick).
const RIM_THICK: f64 = 0.038 / 0.35;
/// A brace (a 2 by 6: 38 by 140 mm), on a bent whose piles stand more
/// than [`BRACED_OVER`] (about 1.2 m) clear of the ground under the cap,
/// from the cap's foot to this far over the ground.
const BRACE: (f64, f64) = (0.038 / 0.35, 0.14 / 0.35);
const BRACED_OVER: f64 = 1.2 / 0.35;
const BRACE_FOOT: f64 = 0.3 / 0.35;

/// Piles darkened by the wet (treated pine soaked at its foot), and the
/// sawn timbers above them, a little lighter: the boards' own weathered
/// greys and browns.
const PILE_WOOD: Color3 = Color3::new(0.34, 0.29, 0.23);
const BEAM_WOOD: Color3 = Color3::new(0.47, 0.4, 0.31);

/// The trestle under `path` along `run` (its span's frames, the line's
/// points with the deck's top over them), its piles down to `ground`.
pub(super) fn trestle(
    path: &PathSettings,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    if run.len() < 2 {
        return;
    }
    let half = f64::from(path.width) / 2.0;
    // Under the deck the boards lie on (`roads::surface`, down to BURY).
    let deck_foot = -BURY;
    let cap_foot = deck_foot - CAP.1;
    // The deck the boards lie on (`roads::surface`, down to BURY) stands
    // for their stringers; a rim board down each side, from its foot to
    // just under the boards, shows as the deck's edge (a 2 by 10 rim
    // joist and the boards' ends, about 27 cm deep).
    let rim_top = f64::from(crate::paths::SURFACE_RISE);
    let mut rims = Default::default();
    for side in [-1.0, 1.0] {
        let (a, b) = (side * half, side * (half + RIM_THICK));
        let section = rect(a.min(b), a.max(b), deck_foot, rim_top);
        let mut rim = loft(run, &vec![section; run.len()], 0.0);
        // Its grain along the board, not up it (a loft's texture runs
        // round its section first).
        for uv in &mut rim.uvs {
            uv.swap(0, 1);
        }
        add(&mut rims, rim);
    }
    put(out, piece("TrestleRims", rims, Material::Wood, BEAM_WOOD));
    // Bents: one at each end, and evenly between, none more than
    // BENT_PITCH apart.
    let (start, end) = (run[0].along, run[run.len() - 1].along);
    let gaps = ((end - start) / BENT_PITCH).ceil().max(1.0) as usize;
    let (mut piles, mut caps, mut braces) = Default::default();
    let pile_x = half - PILE_IN;
    for k in 0..=gaps {
        // (The end bents a pile's radius in, under the deck.)
        let along = (start + (end - start) * k as f64 / gaps as f64)
            .clamp(start + PILE_RADIUS * 2.0, end - PILE_RADIUS * 2.0);
        let f = frame_at(run, along);
        let cap = rect(-half - CAP_PAST, half + CAP_PAST, cap_foot, deck_foot);
        add(&mut caps, bent_beam(&f, &cap));
        let mut feet = [None; 2];
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let x = side * pile_x;
            let Some(g) = ground_beside(ground, &f, x, 0.0) else {
                continue;
            };
            let p = f.point(x, 0.0);
            let top = f.at.y + cap_foot;
            if top <= g {
                continue;
            }
            add(
                &mut piles,
                cylinder(DVec2::new(p.x, p.z), PILE_RADIUS, g - PILE_BURY, top),
            );
            feet[i] = Some(g);
        }
        // X bracing between two tall piles, on the bent's face.
        if let [Some(gl), Some(gr)] = feet {
            let top = f.at.y + cap_foot;
            if top - gl.max(gr) > BRACED_OVER {
                let face = f.way * (CAP.0 / 2.0 + BRACE.0 / 2.0);
                let at = |x: f64, y: f64| {
                    let p = f.point(x, 0.0);
                    DVec3::new(p.x, y, p.z) + face
                };
                let x = pile_x - PILE_RADIUS * 0.5;
                for (from, to) in [((-x, gl), (x, gr)), ((x, gr), (-x, gl))] {
                    let foot = at(from.0, from.1 + BRACE_FOOT);
                    let head = at(to.0, top - BRACE.1 * 0.6);
                    add(&mut braces, member(foot, head, BRACE.0, BRACE.1));
                }
            }
        }
    }
    put(out, piece("TrestlePiles", piles, Material::Wood, PILE_WOOD));
    put(out, piece("TrestleCaps", caps, Material::Wood, BEAM_WOOD));
    put(
        out,
        piece("TrestleBraces", braces, Material::Wood, BEAM_WOOD),
    );
}

/// A cap beam across the path at `f`: `section` (across and up from the
/// line) lofted the beam's thickness along it.
fn bent_beam(f: &Frame, section: &[DVec2]) -> axcenity_mesh_edit::profile::Body {
    let frames = [f.moved(-CAP.0 / 2.0), f.moved(CAP.0 / 2.0)];
    // Square across the path, level, whatever its slope.
    let frames = frames.map(|g| Frame {
        at: DVec3::new(g.at.x, f.at.y, g.at.z),
        ..g
    });
    loft(&frames, &[section.to_vec(), section.to_vec()], 0.0)
}
