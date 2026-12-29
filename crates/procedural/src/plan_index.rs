//! A road's plan (its line seen from above) cut into blocks of segments,
//! each with its box, so the segment nearest a place is found without
//! measuring every one: blocks whose box is farther than the nearest found
//! so far are passed over. A road's mesh asks where each of its corners is
//! against each road it comes into (`roads::Crown`, `cut_away_inside`), and
//! measuring every segment of each made laying a sixth road in a small town
//! take over a minute (Paul, 2026-12-29: "incredibly laggy").
//!
//! [`nearest`] gives exactly what [`junctions::nearest`](crate::junctions::nearest)
//! does, the first of equally near segments included.

use glam::DVec2;

use crate::junctions::{Near, right};

/// A run of segments and the box round them.
#[derive(Clone, Debug)]
struct Block {
    /// Segments `start..end` (segment `i` runs from point `i` to `i + 1`).
    start: usize,
    end: usize,
    min: DVec2,
    max: DVec2,
}

impl Block {
    /// The square of how far `at` is from the box: 0 inside it.
    fn distance_squared(&self, at: DVec2) -> f64 {
        let out = (self.min - at).max(at - self.max).max(DVec2::ZERO);
        out.length_squared()
    }
}

/// A plan's blocks.
#[derive(Clone, Debug, Default)]
pub struct PlanIndex {
    blocks: Vec<Block>,
}

impl PlanIndex {
    pub fn new(plan: &[DVec2]) -> PlanIndex {
        let segments = plan.len().saturating_sub(1);
        // About as many blocks as segments in each, so a long road costs
        // about the square root of its length.
        let size = ((segments as f64).sqrt().ceil() as usize).max(8);
        let blocks = (0..segments)
            .step_by(size)
            .map(|start| {
                let end = (start + size).min(segments);
                let (min, max) = plan[start..=end].iter().fold(
                    (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                    |(min, max), &p| (min.min(p), max.max(p)),
                );
                Block {
                    start,
                    end,
                    min,
                    max,
                }
            })
            .collect();
        PlanIndex { blocks }
    }
}

/// The point of `plan` (with its `along`, indexed by `index`) nearest `at`.
pub fn nearest(plan: &[DVec2], along: &[f64], index: &PlanIndex, at: DVec2) -> Option<Near> {
    let last = plan.len().checked_sub(2)?;
    let mut order: Vec<(f64, usize)> = index
        .blocks
        .iter()
        .enumerate()
        .map(|(i, block)| (block.distance_squared(at), i))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // The nearest so far: its distance squared, segment and how far along.
    let mut best: Option<(f64, usize, f64)> = None;
    for (bound, block) in order {
        if best.is_some_and(|(d, ..)| bound > d) {
            break;
        }
        let block = &index.blocks[block];
        for i in block.start..block.end {
            let (a, b) = (plan[i], plan[i + 1]);
            let step = b - a;
            let length = step.length();
            if length < 1e-9 {
                continue;
            }
            let raw = (at - a).dot(step / length) / length;
            let t = raw.clamp(0.0, 1.0);
            let distance = (a + step * t).distance_squared(at);
            // As a scan from the first segment: a later one only when
            // strictly nearer.
            let better = match best {
                None => true,
                Some((d, j, _)) => distance < d || (distance == d && i < j),
            };
            if better {
                best = Some((distance, i, raw));
            }
        }
    }
    let (_, i, raw) = best?;
    let (a, b) = (plan[i], plan[i + 1]);
    let step = b - a;
    let length = step.length();
    let tangent = step / length;
    let t = raw.clamp(0.0, 1.0);
    let point = a + step * t;
    Some(Near {
        along: along[i] + length * t,
        point,
        tangent,
        offset: (at - point).dot(right(tangent)),
        segment: i,
        t,
        beside: !((i == 0 && raw < 0.0) || (i == last && raw > 1.0)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indexed_nearest_is_the_same_as_measuring_every_segment() {
        // A winding road with a doubled point and a sharp bend.
        let mut plan: Vec<DVec2> = (0..300)
            .map(|i| {
                let t = i as f64 * 0.05;
                DVec2::new(t * 40.0, (t * 1.7).sin() * 60.0 + (t * 0.3).cos() * 25.0)
            })
            .collect();
        plan.insert(120, plan[120]);
        plan.push(DVec2::new(500.0, -200.0));
        let mut along = vec![0.0];
        for pair in plan.windows(2) {
            along.push(along.last().unwrap() + pair[0].distance(pair[1]));
        }
        let index = PlanIndex::new(&plan);
        let mut seed = 12345u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..5000 {
            let at = DVec2::new(next() * 900.0 - 200.0, next() * 600.0 - 300.0);
            let want = crate::junctions::nearest(&plan, &along, at).unwrap();
            let got = nearest(&plan, &along, &index, at).unwrap();
            assert_eq!(got.segment, want.segment, "at {at}");
            assert_eq!(got.beside, want.beside, "at {at}");
            assert!((got.offset - want.offset).abs() < 1e-9, "at {at}");
            assert!((got.along - want.along).abs() < 1e-9, "at {at}");
        }
        // On a point shared by two segments, the first is taken.
        let got = nearest(&plan, &along, &index, plan[50]).unwrap();
        assert_eq!(got.segment, crate::junctions::nearest(&plan, &along, plan[50]).unwrap().segment);
    }
}
