//! The car ferry's passenger deck and what stands on it: a deck bridging
//! across the car deck between the casings' level tops, a truck's height
//! clear under it; on it a lounge with a band of windows all round, an
//! open deck at each end of it with railings and a stair down to the car
//! deck; on the lounge a smaller wheelhouse on a short base, one band of
//! windows leaning out all round it; on that the mast.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::casings::{CASING_LEVEL, CASING_TOP, inner, outer};
use super::{lounge, prism};
use crate::street_kit::{m, shapes};

/// The room clear over the car deck under the passenger deck (a truck's
/// 4.5 m and more), and how far either side of the middle it bridges.
pub(super) const CLEAR: f64 = 4.9;
pub(super) const BRIDGE: f64 = 9.0;
/// How far either side of the middle the lounge runs, how far in from
/// the casings' out faces its sides are, and its height.
pub(super) const LOUNGE: f64 = 6.5;
pub(super) const LOUNGE_IN: f64 = 0.8;
use super::lounge::TWEEN;
/// The wheelhouse: its base's half length and half width and height,
/// its own half length and width over it, the height of its wall under
/// the windows, the windows' height and how far they lean out.
pub(super) const BASE: (f64, f64, f64) = (2.0, 3.2, 0.9);
pub(super) const CAB: (f64, f64) = (2.6, 4.4);
pub(super) const CAB_WALL: f64 = 0.9;
pub(super) const CAB_GLASS: f64 = 1.4;
pub(super) const LEAN: f64 = 0.35;
/// The mast's height over the wheelhouse roof.
pub(super) const MAST_TALL: f64 = 7.0;
/// A railing's height, and how far apart its posts are at most.
pub(super) const RAIL_HIGH: f64 = 1.1;
const POST_GAP: f64 = 1.5;
/// The stairs down to the car deck: their width, how steep (degrees) and
/// each step's rise.
const STAIR_WIDE: f64 = 0.9;
pub(super) const STAIR_STEEP: f64 = 40.0;
const STEP_RISE: f64 = 0.2;

/// What the passenger deck is made of.
#[derive(Default)]
pub(super) struct Upper {
    /// The bridge deck, the wheelhouse roof (white).
    pub white: Body,
    /// The lounge roof, the wheelhouse and its base (dark).
    pub dark: Body,
    pub glass: Body,
    pub frames: Body,
    pub railings: Body,
    pub stairs: Body,
    pub mast: Body,
    pub lounge: lounge::Lounge,
    /// Where its railings run (metres, at the deck they stand on), and
    /// each stair step's tread (its low and high corners), for what's
    /// solid of it.
    pub rails: Vec<(DVec3, DVec3)>,
    pub steps: Vec<(DVec3, DVec3)>,
}

fn tube(body: &mut Body, points: &[DVec3], radius: f64) {
    let units: Vec<DVec3> = points.iter().map(|p| *p / 0.35).collect();
    shapes::add(body, shapes::tube(&units, m(radius), 8));
}

fn block(body: &mut Body, a: [f64; 3], b: [f64; 3]) {
    shapes::add(body, shapes::mbox(a, b, 0.0, false));
}

/// A railing from `a` to `b` (metres, at the floor): posts no further
/// apart than `POST_GAP`, a top rail and a middle one.
pub(super) fn railing(body: &mut Body, a: DVec3, b: DVec3) {
    let up = DVec3::Y * RAIL_HIGH;
    let posts = ((b - a).length() / POST_GAP).ceil().max(1.0) as usize;
    for k in 0..=posts {
        let p = a.lerp(b, k as f64 / posts as f64);
        tube(body, &[p, p + up], 0.025);
    }
    tube(body, &[a + up, b + up], 0.03);
    tube(body, &[a + up * 0.5, b + up * 0.5], 0.018);
}

/// A railing from `a` to `b` on the passenger deck, kept in `rails`.
fn rail(made: &mut Upper, a: DVec3, b: DVec3) {
    railing(&mut made.railings, a, b);
    made.rails.push((a, b));
}

/// How high the passenger deck's levels are over the keel, metres.
#[derive(Clone, Copy, Debug)]
pub(super) struct Levels {
    /// The bridge deck the lounge stands on.
    pub floor: f64,
    /// The top of the lounge's roof.
    pub lounge_top: f64,
    /// The wheelhouse's wall under its windows.
    pub cab: f64,
    /// The top of the wheelhouse's roof, where the mast stands.
    pub roof_top: f64,
}

/// The levels of a passenger deck over a car deck `deck` over the keel.
pub(super) fn levels(deck: f64) -> Levels {
    let floor = deck + CASING_TOP;
    let lounge_top = floor + TWEEN + 0.22;
    let cab = lounge_top + BASE.2;
    Levels {
        floor,
        lounge_top,
        cab,
        roof_top: cab + CAB_WALL + CAB_GLASS + 0.25,
    }
}

/// The passenger deck over a car deck `deck` over the keel.
pub(super) fn upper(deck: f64) -> Upper {
    let mut made = Upper::default();
    let floor = deck + CASING_TOP;
    let (zi, zo) = (inner(0.0), outer(0.0));
    // The bridge across the car deck.
    prism(
        &mut made.white,
        &[
            (-BRIDGE, deck + CLEAR),
            (BRIDGE, deck + CLEAR),
            (BRIDGE, floor),
            (-BRIDGE, floor),
        ],
        -zi - 0.05,
        zi + 0.05,
    );
    // The lounge: light walls, a band of windows all round with posts
    // between the panes, a dark roof overhanging it.
    let (lx, lz) = (LOUNGE, zo - LOUNGE_IN);
    made.lounge = lounge::lounge(floor, lx, lz);
    let roof = floor + TWEEN;
    block(
        &mut made.dark,
        [-lx - 0.3, roof, -lz - 0.3],
        [lx + 0.3, roof + 0.22, lz + 0.3],
    );
    // The wheelhouse on the lounge roof: a short base, the wheelhouse
    // wider over it, its windows one band leaning out all round.
    let base = roof + 0.22;
    block(
        &mut made.dark,
        [-BASE.0, base, -BASE.1],
        [BASE.0, base + BASE.2, BASE.1],
    );
    let cab = base + BASE.2;
    block(
        &mut made.dark,
        [-CAB.0, cab, -CAB.1],
        [CAB.0, cab + CAB_WALL, CAB.1],
    );
    let (g0, g1) = (cab + CAB_WALL, cab + CAB_WALL + CAB_GLASS);
    let low = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(sx, sz)| DVec3::new(sx * CAB.0, g0, sz * CAB.1));
    let high = low.map(|p| DVec3::new(p.x + p.x.signum() * LEAN, g1, p.z + p.z.signum() * LEAN));
    let centre = DVec3::new(0.0, m(g0), 0.0);
    for k in 0..4 {
        let j = (k + 1) % 4;
        let corners = [low[k], low[j], high[j], high[k]].map(|p| p / 0.35);
        super::casings::face_out(&mut made.glass, &corners, centre);
        // Its frames, dark as the wheelhouse: a heavy post at each corner
        // and lighter ones between, a rail along the top and the bottom.
        for t in [0.0, 0.25, 0.5, 0.75] {
            tube(
                &mut made.dark,
                &[low[k].lerp(low[j], t), high[k].lerp(high[j], t)],
                if t == 0.0 { 0.1 } else { 0.065 },
            );
        }
        tube(&mut made.dark, &[high[k], high[j]], 0.08);
        tube(&mut made.dark, &[low[k], low[j]], 0.06);
    }
    // Under the leaning glass, a sill closing it to the wall below.
    block(
        &mut made.dark,
        [-CAB.0 - 0.02, g0 - 0.06, -CAB.1 - 0.02],
        [CAB.0 + 0.02, g0, CAB.1 + 0.02],
    );
    let top = g1;
    let (rx, rz) = (CAB.0 + LEAN + 0.3, CAB.1 + LEAN + 0.3);
    block(&mut made.white, [-rx, top, -rz], [rx, top + 0.25, rz]);
    // The open decks: railings round the bridge's ends over the car deck
    // and along the casings' level tops, both edges, closed across where
    // the slopes begin; a gap at each stair's head.
    let at = |x: f64, z: f64| DVec3::new(x, floor, z);
    for out in [-1.0, 1.0] {
        let x = out * BRIDGE;
        // The stair on this end stands by the +Z casing at +X, by the
        // -Z one at -X: the ship's the same turned end for end.
        let side = out;
        let gap = (side * (zi - STAIR_WIDE - 0.1), side * zi);
        let (g0, g1) = (gap.0.min(gap.1), gap.0.max(gap.1));
        rail(&mut made, at(x, -zi), at(x, g0));
        rail(&mut made, at(x, g1), at(x, zi));
        for s in [-1.0, 1.0] {
            rail(
                &mut made,
                at(0.0, s * (zo - 0.1)),
                at(out * CASING_LEVEL, s * (zo - 0.1)),
            );
            rail(
                &mut made,
                at(x, s * (zi + 0.1)),
                at(out * CASING_LEVEL, s * (zi + 0.1)),
            );
            rail(
                &mut made,
                at(out * CASING_LEVEL, s * (zi + 0.1)),
                at(out * CASING_LEVEL, s * (zo - 0.1)),
            );
        }
        stair(&mut made, deck, out);
    }
    // The mast on the wheelhouse's roof: a tall pole held by two raked
    // legs, a yard across it for the lamps and the radar.
    let foot = top + 0.25;
    let head = DVec3::new(0.0, foot + MAST_TALL, 0.0);
    tube(&mut made.mast, &[DVec3::new(0.0, foot, 0.0), head], 0.16);
    for z in [-2.4, 2.4] {
        tube(
            &mut made.mast,
            &[
                DVec3::new(0.0, foot, z),
                DVec3::new(0.0, foot + MAST_TALL * 0.7, 0.0),
            ],
            0.09,
        );
    }
    let yard = foot + MAST_TALL * 0.72;
    tube(
        &mut made.mast,
        &[DVec3::new(0.0, yard, -1.8), DVec3::new(0.0, yard, 1.8)],
        0.07,
    );
    made
}

/// The stair at end `out` from the bridge's end down to the car deck,
/// along the casing on side `out`'s inside: stringers, treads, a handrail
/// each side.
fn stair(made: &mut Upper, deck: f64, out: f64) {
    let rise = CASING_TOP;
    let run = rise / STAIR_STEEP.to_radians().tan();
    let z_wall = out * inner(0.0);
    let z_in = z_wall - out * (STAIR_WIDE + 0.1);
    let z_mid = (z_wall + z_in) / 2.0;
    let steps = (rise / STEP_RISE).round() as usize;
    let tread = run / steps as f64;
    let x_top = out * BRIDGE;
    let along = |k: f64| x_top + out * tread * k;
    for k in 0..steps {
        let y = deck + rise - STEP_RISE * (k + 1) as f64;
        let (xa, xb) = (along(k as f64), along(k as f64 + 1.0));
        let (low, high) = (
            [xa.min(xb), y - 0.04, z_mid - STAIR_WIDE / 2.0],
            [xa.max(xb), y, z_mid + STAIR_WIDE / 2.0],
        );
        block(&mut made.stairs, low, high);
        made.steps.push((DVec3::from(low), DVec3::from(high)));
    }
    let top = DVec3::new(x_top, deck + rise, 0.0);
    let bottom = DVec3::new(along(steps as f64), deck, 0.0);
    for z in [z_mid - STAIR_WIDE / 2.0, z_mid + STAIR_WIDE / 2.0] {
        let (a, b) = (top + DVec3::Z * z, bottom + DVec3::Z * z);
        tube(
            &mut made.stairs,
            &[a - DVec3::Y * 0.15, b - DVec3::Y * 0.15],
            0.06,
        );
        let up = DVec3::Y * 0.9;
        tube(&mut made.railings, &[a + up, b + up], 0.03);
        for t in [0.0, 0.33, 0.66, 1.0] {
            let p = a.lerp(b, t);
            tube(&mut made.railings, &[p, p + up], 0.025);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheelhouse_is_smaller_than_the_lounge_and_the_stairs_reach_the_car_deck() {
        assert!(CAB.0 + LEAN < LOUNGE && CAB.1 + LEAN < outer(0.0) - LOUNGE_IN);
        assert!(
            BASE.0 < CAB.0 && BASE.1 < CAB.1,
            "a base under it, narrower"
        );
        const { assert!(LOUNGE < BRIDGE, "an open deck at each end of the lounge") };
        let run = CASING_TOP / STAIR_STEEP.to_radians().tan();
        assert!(
            BRIDGE + run < 20.0,
            "the stair lands on the car deck mid-ship"
        );
        const { assert!(CLEAR >= 4.5) };
    }
}
