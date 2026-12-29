//! Brackets under a roof's eaves (Paul's architecture pieces, 2026-12-23):
//! a model of a corbel or a bracket set along each eave, its back against
//! the wall's face and its top under the eaves, at most `BracketSpacing`
//! apart.
//!
//! A bracket model is set up as a PlanOpening's `Model` is: Y up, its
//! front (-Z) facing out of the wall, its back face on +Z. Each is scaled
//! from the model's own size so it reaches from the wall's face to just
//! inside the fascia, keeping its proportions unless the roof's
//! `BracketHeight` asks for another height.

use super::roof_edges::Eaves;
use super::roofs::{Roof, UnderEaves};
use super::*;

/// Units: how far short of the eaves' edge (the fascia's back) a
/// bracket's front stops.
const SHORT_OF_EDGE: f32 = 0.03;
/// Units a bracket keeps clear of a gable end, past its own half width.
const CLEAR_OF_END: f32 = 0.25;
/// What a bracket's top is under a boxed soffit. Kept in step with
/// `roof_edges`: the soffit's top is this far under the fascia's top
/// (`SOFFIT_DROP`) and the board this thick (`SOFFIT`).
const SOFFIT_DROP: f32 = 0.68;
const SOFFIT: f32 = 0.07;
/// A bracket's proportions (width, height, depth) while its model isn't
/// loaded, or has no size.
const FALLBACK: Vec3 = Vec3::new(0.35, 1.3, 1.0);

/// The brackets a roof asks for under its eaves (`Brackets`).
#[derive(Clone, Debug, PartialEq)]
pub struct Brackets {
    /// The project model drawn for each.
    pub model: String,
    /// Units: the most between two brackets' middles along an eave.
    pub spacing: f32,
    /// Units: each one's height; 0 keeps the model's proportions.
    pub height: f32,
    /// The model's own size (width, height, depth) in units, once it's
    /// known (`make_plan_item` reads it from the loaded model).
    pub size: Option<Vec3>,
}

impl Brackets {
    /// What `roof` (a PlanRoof) asks for: none without a model.
    pub(super) fn of(roof: &axcenity_core::Instance) -> Option<Brackets> {
        Some(Brackets {
            model: path(roof, "Brackets")?,
            spacing: number(roof, "BracketSpacing", 4.0).clamp(0.5, 1000.0),
            height: number(roof, "BracketHeight", 0.0).clamp(0.0, 100.0),
            size: None,
        })
    }

    /// Width, height and depth of each bracket reaching `depth` out from
    /// the wall: the model's proportions scaled to that depth, its height
    /// `height` if that's set.
    pub fn sized(&self, depth: f32) -> Vec3 {
        let own = self
            .size
            .filter(|size| size.min_element() > 1e-4)
            .unwrap_or(FALLBACK);
        let scale = depth / own.z;
        let height = if self.height > 0.0 {
            self.height
        } else {
            own.y * scale
        };
        Vec3::new(own.x * scale, height, depth)
    }
}

impl Eaves<'_> {
    /// The brackets `roof` asks for, along each of its eaves, in `out`.
    pub(super) fn brackets(&self, out: &mut Vec<Block>, roof: &Roof) {
        let Some(brackets) = &roof.brackets else {
            return;
        };
        let (outer, ends, o) = (self.outer, self.ends, self.overhang);
        let n = outer.len();
        let depth = o - SHORT_OF_EDGE;
        if n < 3 || ends.len() != n || depth < 0.05 {
            return;
        }
        let size = brackets.sized(depth);
        let rise = self.pitch.tan();
        // Under the soffit board, or under the slope where the bracket's
        // front is (the slope's underside is lowest there).
        let top = match roof.under_eaves {
            UnderEaves::Boxed => {
                let underside = self.base - o * rise;
                (self.top - SOFFIT_DROP).min(underside - 0.02) - SOFFIT
            }
            UnderEaves::Open | UnderEaves::Plain => self.base - depth * rise,
        };
        let look = Look::Model(brackets.model.clone());
        for i in (0..n).filter(|&i| !ends[i]) {
            let (a, b) = (outer[i], outer[(i + 1) % n]);
            let length = a.distance(b);
            let d = (b - a) / length.max(1e-6);
            // Towards the wall (its back, +Z) from out under the eaves.
            let inward = d.perp();
            // Clear of the corner where this eave meets the next one's
            // soffit, or of a gable end: the roof runs on past a gable
            // wall by the overhang, and a bracket needs the wall behind it.
            let clear = |j: usize| {
                let end = if self.gable(j) { CLEAR_OF_END } else { 0.0 };
                self.corner_reach(j) + size.x / 2.0 + end
            };
            let (from, to) = (clear((i + n - 1) % n), length - clear((i + 1) % n));
            for along in spots(from, to, brackets.spacing) {
                let foot = a + d * along;
                let middle = foot - inward * (depth / 2.0);
                out.push(Block {
                    name: "Bracket",
                    center: Vec3::new(middle.x, top - size.y / 2.0, middle.y),
                    rotation: turn(d),
                    size,
                    look: look.clone(),
                });
            }
        }
    }
}

/// Where brackets go between `from` and `to` along an eave: evenly, one
/// at each end and at most `spacing` apart, or one in the middle when
/// there's no room for two.
fn spots(from: f32, to: f32, spacing: f32) -> Vec<f32> {
    if to < from {
        // Too short to keep clear at both ends: one in the middle, if
        // that's still clear of the ends by half the shortfall.
        return if from - to < spacing.min(1.0) {
            vec![(from + to) / 2.0]
        } else {
            Vec::new()
        };
    }
    let gaps = ((to - from) / spacing).ceil().max(1.0) as usize;
    if to - from < 1e-3 {
        return vec![from];
    }
    (0..=gaps)
        .map(|k| from + (to - from) * k as f32 / gaps as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_are_even_with_one_at_each_end_and_no_gap_over_the_spacing() {
        let spots = spots(1.0, 11.0, 4.0);
        assert_eq!(spots.len(), 4, "{spots:?}");
        assert!((spots[0] - 1.0).abs() < 1e-5 && (spots[3] - 11.0).abs() < 1e-5);
        for pair in spots.windows(2) {
            assert!(pair[1] - pair[0] <= 4.0 + 1e-5);
        }
        assert_eq!(super::spots(3.0, 2.5, 4.0), vec![2.75]);
        assert!(super::spots(10.0, 2.0, 4.0).is_empty());
    }

    #[test]
    fn a_bracket_keeps_its_models_proportions_unless_given_a_height() {
        let mut brackets = Brackets {
            model: "assets/models/corbel.glb".into(),
            spacing: 4.0,
            height: 0.0,
            size: Some(Vec3::new(0.5, 1.7, 0.7)),
        };
        let size = brackets.sized(1.4);
        assert!((size - Vec3::new(1.0, 3.4, 1.4)).length() < 1e-5, "{size}");
        brackets.height = 2.0;
        assert!((brackets.sized(1.4) - Vec3::new(1.0, 2.0, 1.4)).length() < 1e-5);
        // Not loaded yet: the fallback proportions.
        brackets.size = None;
        brackets.height = 0.0;
        assert!((brackets.sized(1.0) - FALLBACK).length() < 1e-5);
    }
}
