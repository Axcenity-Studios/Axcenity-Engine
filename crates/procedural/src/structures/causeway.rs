//! Riprap: rough stone laid down an embankment's sides, from the road's
//! edge to where the side meets the ground, as a causeway over wetland or
//! shallow water has.
//!
//! Apply fills an embankment's sides from the road's edge down 1 unit in
//! [`SKIRT_RUN`] to the ground. The stone lies on that slope: its foot is
//! found where the ground stands above the slope, so it's the same
//! before Apply (the slope meets the old ground) and after it (the ground
//! leaves the slope there).

use axcenity_core::{Color3, Material};
use glam::DVec2;

use super::shapes::{Frame, loft};
use super::{ground_beside, piece, put};
use crate::elevation::{LONGEST_SKIRT, SKIRT_RUN};
use crate::paths::PathSettings;
use crate::roads::Piece;

/// Strips the stone is laid in down the slope, so it can be rough.
const STRIPS: usize = 12;
/// Units the stone stands above the slope and reaches under it.
const ABOVE: f64 = 0.5;
const UNDER: f64 = 0.5;
/// The most units a stone's corner is moved.
const ROUGH: f64 = 0.35;
/// The least slope (units out) worth laying stone on.
const SHORTEST: f64 = 1.0;
/// Units the ground may stand above the slope and still be on it.
const ON_SLOPE: f64 = 0.2;

const RIPRAP: Color3 = Color3::new(0.5, 0.49, 0.46);

/// Lays riprap down each side of the fill `run` (frames along the road,
/// in order) into `out`.
pub(super) fn riprap(
    path: &PathSettings,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let span = f64::from(path.span());
    let edge = f64::from(path.ground_offset(path.span()));
    let run_per_up = f64::from(SKIRT_RUN);
    for sign in [1.0, -1.0] {
        // How far out each frame's slope reaches before meeting the
        // ground.
        let reach: Vec<f64> = run
            .iter()
            .map(|f| {
                let top = f.at.y + edge;
                let mut out_by = 0.0;
                while out_by < f64::from(LONGEST_SKIRT) {
                    let slope = top - out_by / run_per_up;
                    match ground_beside(ground, f, sign * (span + out_by), 0.0) {
                        Some(g) if g > slope + ON_SLOPE => break,
                        None => break,
                        _ => out_by += 1.0,
                    }
                }
                out_by
            })
            .collect();
        // Smoothed along the road so the stone's foot doesn't jump.
        let smooth: Vec<f64> = (0..reach.len())
            .map(|k| {
                let window = &reach[k.saturating_sub(2)..=(k + 2).min(reach.len() - 1)];
                if reach[k] < SHORTEST {
                    0.0
                } else {
                    window.iter().sum::<f64>() / window.len() as f64
                }
            })
            .collect();
        let mut k = 0;
        while k < run.len() {
            if smooth[k] < SHORTEST {
                k += 1;
                continue;
            }
            let start = k;
            while k < run.len() && smooth[k] >= SHORTEST {
                k += 1;
            }
            if k - start < 2 {
                continue;
            }
            let frames = &run[start..k];
            for strip in 0..STRIPS {
                let sections: Vec<Vec<DVec2>> = frames
                    .iter()
                    .zip(&smooth[start..k])
                    .map(|(_, &reach)| {
                        let at = |t: f64| {
                            // From the road's edge (its top kept under
                            // it) to a little past the foot.
                            let out_by = 0.2 + (reach + 0.6) * t;
                            let x = span + out_by;
                            let y = edge
                                - out_by / run_per_up
                                - if t == 0.0 { ABOVE + 0.1 } else { 0.0 };
                            (x * sign, y)
                        };
                        let t0 = strip as f64 / STRIPS as f64;
                        let t1 = (strip + 1) as f64 / STRIPS as f64;
                        let (x0, y0) = at(t0);
                        let (x1, y1) = at(t1);
                        vec![
                            DVec2::new(x0, y0 - UNDER),
                            DVec2::new(x1, y1 - UNDER),
                            DVec2::new(x1, y1 + ABOVE),
                            DVec2::new(x0, y0 + ABOVE),
                        ]
                    })
                    .collect();
                put(
                    out,
                    piece(
                        "Riprap",
                        loft(frames, &sections, ROUGH),
                        Material::Slate,
                        RIPRAP,
                    ),
                );
            }
        }
    }
}
