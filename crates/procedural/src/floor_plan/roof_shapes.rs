//! How each pitched PlanRoof shape is built from the outline's straight
//! skeleton ([`slopes_staged`](super::roofs::slopes_staged)).
//!
//! Every pitched shape is the same two things:
//!
//! - **Which edges move in, and when.** An edge moving in at speed 1
//!   sweeps a slope; one standing still (speed 0) sweeps an upright gable
//!   end. The speeds can change at set times: a Dutch gable is a hip roof
//!   whose short ends stop moving partway up (the small gable on top), a
//!   clipped gable is a gable whose ends start moving near the top (the
//!   small hip at the peak).
//! - **How high the roof is, `t` in from its foot** ([`Profile`]): one
//!   straight rise, or a steep lower band and a shallower upper one
//!   (gambrel, mansard). Each band's foot is a time the skeleton stops
//!   at, so every triangle lies in one band and stays flat.
//!
//! `t` is a time of the skeleton: how far an edge moving at speed 1 has
//! come in on the plan.

use super::roofs::{Roof, RoofShape, gable_ends, slopes_staged};
use super::*;

/// How much of a roof's height its parts take when their own height is
/// left at 0, as a share of its peak's time in (`t`).
const GAMBREL_BREAK: f32 = 0.4;
const MANSARD_BREAK: f32 = 0.2;
const DUTCH_BREAK: f32 = 0.2;
const CLIPPED_BREAK: f32 = 0.65;
/// Degrees a gambrel's and a mansard's lower slopes rise when their
/// `LowerPitch` is left at 0.
const GAMBREL_LOWER: f32 = 58.0;
const MANSARD_LOWER: f32 = 70.0;
/// A saltbox's back slope moves in this much faster than its front, so
/// its ridge sits two sevenths of the way back and its back slope is
/// longer and shallower.
const SALTBOX_BACK: f32 = 2.5;

/// How high a roof's slopes are `t` in from their foot: bands, each its
/// start (in `t`) and its rise per unit of `t`. The first starts at 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub bands: Vec<(f32, f32)>,
}

impl Profile {
    pub fn straight(rise: f32) -> Profile {
        Profile {
            bands: vec![(0.0, rise)],
        }
    }

    /// The height `t` in, from the foot (below it before the foot, at the
    /// first band's rise: the eaves).
    pub fn height(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return t * self.bands[0].1;
        }
        let mut height = 0.0;
        for (k, &(from, rise)) in self.bands.iter().enumerate() {
            if t <= from {
                break;
            }
            let to = self.bands.get(k + 1).map_or(f32::INFINITY, |b| b.0);
            height += (t.min(to) - from) * rise;
        }
        height
    }

    /// The rise per unit of `t` at `t`.
    pub fn rise_at(&self, t: f32) -> f32 {
        self.bands
            .iter()
            .rev()
            .find(|(from, _)| *from <= t + 1e-4)
            .map_or(self.bands[0].1, |b| b.1)
    }

    /// Where one band ends and the next starts.
    pub fn breaks(&self) -> impl Iterator<Item = f32> + '_ {
        self.bands.iter().skip(1).map(|b| b.0)
    }
}

/// A pitched roof over one outline, ready to build: which edges are
/// gable ends at the foot (upright from the walls' tops, no eaves), the
/// speeds each edge moves in at from each time on, and the profile.
pub(super) struct Recipe {
    pub ends: Vec<bool>,
    pub stages: Vec<(f32, Vec<f32>)>,
    pub profile: Profile,
}

/// Whether `shape` has gable ends at its foot.
pub fn has_gable_feet(shape: RoofShape) -> bool {
    matches!(
        shape,
        RoofShape::Gable | RoofShape::Gambrel | RoofShape::Saltbox | RoofShape::ClippedGable
    )
}

/// The gable ends `roof`'s shape has anywhere (at the foot or higher
/// up), of `outline`'s edges: the ones chosen by hand (`GableEnds`,
/// [`super::drawn_roofs::chosen_ends`]), else its short ends.
pub(super) fn gable_edges(roof: &Roof, outline: &[Vec2]) -> Vec<bool> {
    let ends = match roof.shape {
        RoofShape::Gable
        | RoofShape::Gambrel
        | RoofShape::Saltbox
        | RoofShape::ClippedGable
        | RoofShape::DutchGable => match &roof.gable_points {
            Some(points) => super::drawn_roofs::chosen_ends(outline, points),
            None => gable_ends(outline),
        },
        _ => vec![false; outline.len()],
    };
    // An edge against a wall it rises to is an end on every shape: its
    // slope climbs to the wall there (`roof_joins.rs`).
    let against = super::roof_joins::against_edges(roof, outline);
    ends.iter()
        .zip(against)
        .map(|(&end, wall)| end || wall)
        .collect()
}

/// The speeds of `outline`'s edges for `shape` with gable `ends`: 0 for
/// an end, 1 for a slope; a saltbox's back faster, a pyramid's edges each
/// as fast as they are far from the middle.
fn speeds(shape: RoofShape, outline: &[Vec2], ends: &[bool]) -> Vec<f32> {
    let n = outline.len();
    let mut speeds: Vec<f32> = ends.iter().map(|&e| if e { 0.0 } else { 1.0 }).collect();
    match shape {
        RoofShape::Saltbox => {
            // Its back is its longest side.
            if let Some(back) = (0..n).filter(|&i| !ends[i]).max_by(|&a, &b| {
                let length = |i: usize| outline[(i + 1) % n].distance(outline[i]);
                length(a).total_cmp(&length(b))
            }) {
                speeds[back] = SALTBOX_BACK;
            }
        }
        // A pyramid needs a convex outline, which shrinks into one point:
        // round an L or any other with an inside corner it's a hip roof.
        RoofShape::Pyramid if convex(outline) => {
            // Each edge's line reaches the middle at the same time: the
            // outline shrinks into a point.
            let middle = centre(outline);
            let far: Vec<f32> = (0..n)
                .map(|i| {
                    let normal = (outline[(i + 1) % n] - outline[i])
                        .normalize_or_zero()
                        .perp();
                    (middle - outline[i]).dot(normal)
                })
                .collect();
            let most = far.iter().copied().fold(0.0f32, f32::max).max(1e-3);
            speeds = far.iter().map(|&d| (d / most).max(0.1)).collect();
        }
        _ => {}
    }
    speeds
}

/// Whether `outline` turns the same way, or runs straight on, at every
/// corner: no inside corner, so a pyramid roof fits it.
pub fn convex(outline: &[Vec2]) -> bool {
    let n = outline.len();
    let turns: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b, c) = (outline[i], outline[(i + 1) % n], outline[(i + 2) % n]);
            (b - a)
                .normalize_or_zero()
                .perp_dot((c - b).normalize_or_zero())
        })
        .collect();
    n >= 3 && (turns.iter().all(|&t| t >= -1e-4) || turns.iter().all(|&t| t <= 1e-4))
}

/// Whether `roof` in `plan`, if it were a pyramid, would be one: every
/// outline it covers is [`convex`]. Round an inside corner it's built as
/// a hip roof instead.
pub fn pyramid_fits(plan: &Plan, roof: &Roof) -> bool {
    super::Layout::of(plan)
        .roof_outlines(plan, roof)
        .iter()
        .all(|outline| convex(outline))
}

/// Where `outline`'s area balances.
fn centre(outline: &[Vec2]) -> Vec2 {
    let n = outline.len();
    let (mut sum, mut twice_area) = (Vec2::ZERO, 0.0);
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let cross = a.perp_dot(b);
        sum += (a + b) * cross;
        twice_area += cross;
    }
    if twice_area.abs() < 1e-6 {
        return outline.iter().copied().sum::<Vec2>() / n.max(1) as f32;
    }
    sum / (3.0 * twice_area)
}

/// How far in the highest point of the skeleton of `outer` at `speeds`
/// is (its peak's time).
fn peak_time(outer: &[Vec2], speeds: &[f32]) -> f32 {
    slopes_staged(outer, &[(0.0, speeds.to_vec())])
        .iter()
        .flat_map(|(corners, _)| corners.iter().map(|c| c.1))
        .fold(0.0, f32::max)
}

/// `roof`'s recipe over `outer` (the slopes' foot, anticlockwise), whose
/// gable ends anywhere are `gables` ([`gable_edges`]) and at the foot
/// `ends`.
pub(super) fn recipe(outer: &[Vec2], roof: &Roof, gables: &[bool], ends: Vec<bool>) -> Recipe {
    let shape = roof.shape;
    let all = vec![1.0; outer.len()];
    let base = speeds(shape, outer, &ends);
    let gabled = speeds(shape, outer, gables);
    let peak = match shape {
        RoofShape::DutchGable => peak_time(outer, &all),
        _ => peak_time(outer, &base),
    }
    .max(1e-3);
    let mut rise = roof.pitch.tan();
    // A height given for the whole roof sets the rise over its peak.
    let straight_height = |rise: f32| {
        if roof.height > 0.0 {
            roof.height / peak
        } else {
            rise
        }
    };
    let lower_rise = |default: f32| {
        let degrees = if roof.lower_pitch > 0.0 {
            roof.lower_pitch
        } else {
            default
        };
        degrees.clamp(1.0, 85.0).to_radians().tan()
    };
    let at = |share: f32, rise: f32| {
        let t = if roof.break_height > 0.0 {
            roof.break_height / rise.max(1e-3)
        } else {
            share * peak
        };
        t.clamp(0.02 * peak, 0.95 * peak)
    };
    match shape {
        RoofShape::Gambrel | RoofShape::Mansard => {
            let (share, default) = if shape == RoofShape::Gambrel {
                (GAMBREL_BREAK, GAMBREL_LOWER)
            } else {
                (MANSARD_BREAK, MANSARD_LOWER)
            };
            let lower = lower_rise(default);
            let split = at(share, lower);
            if roof.height > 0.0 {
                let low = lower * split;
                rise = if roof.height > low + 0.01 {
                    (roof.height - low) / (peak - split).max(1e-3)
                } else {
                    // Too low for the lower band: both bands lowered alike.
                    let scale = roof.height / (low + rise * (peak - split)).max(1e-3);
                    rise *= scale;
                    return Recipe {
                        ends,
                        stages: vec![(0.0, base.clone()), (split, base)],
                        profile: Profile {
                            bands: vec![(0.0, lower * scale), (split, rise)],
                        },
                    };
                };
            }
            Recipe {
                ends,
                stages: vec![(0.0, base.clone()), (split, base)],
                profile: Profile {
                    bands: vec![(0.0, lower), (split, rise)],
                },
            }
        }
        RoofShape::DutchGable => {
            // A hip roof, then a small gable on top over each short end.
            rise = straight_height(rise);
            let split = at(DUTCH_BREAK, rise);
            Recipe {
                ends,
                stages: vec![(0.0, all), (split, gabled)],
                profile: Profile::straight(rise),
            }
        }
        RoofShape::ClippedGable => {
            // A gable, its ends' tops clipped by a small hip.
            rise = straight_height(rise);
            let split = at(CLIPPED_BREAK, rise);
            let mut clipped = base.clone();
            for (speed, &end) in clipped.iter_mut().zip(&ends) {
                if end {
                    *speed = 1.0;
                }
            }
            Recipe {
                ends,
                stages: vec![(0.0, base), (split, clipped)],
                profile: Profile::straight(rise),
            }
        }
        _ => Recipe {
            ends,
            stages: vec![(0.0, base)],
            profile: Profile::straight(straight_height(rise)),
        },
    }
}

/// Whether a triangle of the skeleton stands upright (a gable end, swept
/// by an edge standing still): it has no area on the plan.
pub fn is_upright(corners: &[(Vec2, f32); 3]) -> bool {
    let [a, b, c] = corners.map(|(p, _)| p);
    (b - a).perp_dot(c - a).abs() < 1e-3
}
