//! Loose stones along a gravel footpath's edges: the bigger stones of a
//! park path's gravel, 20 to 50 mm, kicked to its sides by feet and left
//! there (the garden path photos, 2026-12-30). A path painted with the
//! Path Gravel layer lays them ([`pieces`]), a few to each metre, thickest
//! at its edge: inside its edging when it has some, else a little either
//! side of the edge. Like the edging they're left out where the path
//! meets another and up a flight of steps.
//!
//! Sizes are in units (0.35 m). Each stone is a low six-faced pebble
//! ([`hexahedron`]), its top smaller than its foot and turned its own way,
//! all one piece that doesn't collide.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::junctions::Cuts;
use crate::paths::{PathSettings, Surface};
use crate::roads::{Piece, add, kept};
use crate::structures::shapes::hexahedron;

/// The layer whose paths lay stones.
pub const LAYER: &str = "Path Gravel";
/// The piece's name.
pub const NAME: &str = "PathStones";
/// Units between the spots a stone may lie at, along each edge (about
/// 10 cm), and the share of spots that have one: about five a metre.
const SPACING: f64 = 0.1 / 0.35;
const SHARE: f64 = 0.55;
/// A stone's length, least and most (20 to 50 mm: at 15 to 40 they're
/// specks among the gravel's own stones from standing height).
const SHORTEST: f64 = 0.02 / 0.35;
const LONGEST: f64 = 0.05 / 0.35;
/// How far in from the edge stones lie (a stone's own middle): up to
/// 120 mm, most near the edge.
const IN_FROM_EDGE: f64 = 0.12 / 0.35;
/// How far out past the edge they lie on a path without edging (gravel
/// spills a little into the grass).
const OUT_PAST_EDGE: f64 = 0.04 / 0.35;
/// How far inside the edging the nearest stone's middle lies: the
/// longest's half diagonal, so none reaches into the edging.
const INSIDE_EDGING: f64 = LONGEST * 0.75;
/// How far a stone's foot is sunk into the gravel.
const SUNK: f64 = 0.004 / 0.35;
/// The gravel's own grey-buff (as Slate, a little darker, they read as
/// black dots, 2026-12-30).
const STONE_COLOR: Color3 = Color3::new(0.62, 0.6, 0.56);

/// Whether `path` lays stones: a painted Path Gravel path people walk.
pub fn stony(path: &PathSettings) -> bool {
    path.layer.trim().eq_ignore_ascii_case(LAYER)
        && path.surface == Surface::None
        && !path.curbs
        && path.sidewalk <= 0.0
        && !path.wheel_tracks
        && path.width > 0.0
        && path.width <= 8.0
}

/// The stones `path` lays along `line` (open), as one piece; none for a
/// path that isn't [`stony`]. Where each lies is fixed by where it is
/// along the path, so the same path lays the same stones each time.
pub(crate) fn pieces(path: &PathSettings, line: &[DVec3], cuts: &Cuts) -> Vec<Piece> {
    if !stony(path) || line.len() < 2 {
        return Vec::new();
    }
    let along = alongs(line);
    let length = along[along.len() - 1];
    let flights: Vec<(f64, f64)> = crate::hill_steps::flights(path, line)
        .iter()
        .map(|f| (f.low.min(f.high), f.low.max(f.high)))
        .collect();
    let half = f64::from(path.width) / 2.0;
    let edged = crate::path_edging::edged(path);
    let (inner, outer) = if edged {
        (half - IN_FROM_EDGE, half - INSIDE_EDGING)
    } else {
        (half - IN_FROM_EDGE, half + OUT_PAST_EDGE)
    };
    let mut body = Body::default();
    for side in 0..2usize {
        for (from, to) in kept(length, &[&cuts.kerb[side], &flights]) {
            let first = (from / SPACING).ceil() as i64;
            let last = (to / SPACING).floor() as i64;
            for k in first..=last {
                let mut dice = Dice::new(k as u64, side as u64);
                if dice.next() > SHARE {
                    continue;
                }
                let at = (k as f64 + dice.next() - 0.5) * SPACING;
                if at < from || at > to {
                    continue;
                }
                // Thickest at the edge: the square root leans toward it.
                let out = inner + (outer - inner) * dice.next().sqrt();
                let (point, forward) = point_at(line, &along, at);
                let right = DVec3::new(-forward.z, 0.0, forward.x);
                let toward = if side == 0 { -right } else { right };
                let middle = point + toward * out;
                add(&mut body, stone(middle, &mut dice));
            }
        }
    }
    if body.indices.is_empty() {
        return Vec::new();
    }
    vec![Piece {
        name: NAME,
        body,
        material: Material::Concrete,
        color: STONE_COLOR,
        variant: String::new(),
        collides: false,
        shadow: false,
        retroreflection: 0.0,
    }]
}

/// One stone lying at `middle` (on the path's line height).
fn stone(middle: DVec3, dice: &mut Dice) -> Body {
    let long = SHORTEST + (LONGEST - SHORTEST) * dice.next() * dice.next();
    let wide = long * (0.55 + 0.35 * dice.next());
    // Low and rounded: steep sides read black wherever the sun is behind
    // them (2026-12-30), a pebble's lean toward the sky.
    let high = long * (0.22 + 0.18 * dice.next());
    let turn = dice.next() * std::f64::consts::TAU;
    let (along, across) = (
        DVec3::new(turn.cos(), 0.0, turn.sin()),
        DVec3::new(-turn.sin(), 0.0, turn.cos()),
    );
    // The top a little smaller than the foot, and off its middle, so it
    // reads as a rounded pebble, not a box.
    let top = 0.4 + 0.2 * dice.next();
    let lean = (along * (dice.next() - 0.5) + across * (dice.next() - 0.5)) * long * 0.2;
    let foot = middle - DVec3::Y * SUNK;
    let corners = |at: DVec3, scale: f64| {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| at + along * (a * long * 0.5 * scale) + across * (b * wide * 0.5 * scale))
    };
    hexahedron([
        corners(foot, 1.0),
        corners(foot + DVec3::Y * high + lean, top),
    ])
}

/// Units along `line`, seen from above, at each of its points.
fn alongs(line: &[DVec3]) -> Vec<f64> {
    let mut along = vec![0.0];
    for w in line.windows(2) {
        let d = DVec3::new(w[1].x - w[0].x, 0.0, w[1].z - w[0].z).length();
        along.push(along[along.len() - 1] + d);
    }
    along
}

/// The point `at` units along `line` and its way forward, flat.
fn point_at(line: &[DVec3], along: &[f64], at: f64) -> (DVec3, DVec3) {
    let i = along.partition_point(|&a| a < at).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let span = (along[i] - along[i - 1]).max(1e-9);
    let t = ((at - along[i - 1]) / span).clamp(0.0, 1.0);
    let forward = DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(DVec3::Z);
    (a.lerp(b, t), forward)
}

/// Numbers from 0 to 1 that depend only on a spot's number and side.
struct Dice(u64);

impl Dice {
    fn new(spot: u64, side: u64) -> Dice {
        Dice(spot.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ side.wrapping_mul(0xD1B5_4A32_D192_ED03))
    }

    fn next(&mut self) -> f64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}
