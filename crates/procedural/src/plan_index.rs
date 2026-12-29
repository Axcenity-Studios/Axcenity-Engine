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

use glam::{DVec2, Vec2, Vec3};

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
    // The block nearest first, then the others as long as they could
    // hold a nearer segment (no list to sort: this runs for every corner
    // of a road's mesh).
    let first = (0..index.blocks.len()).min_by(|&a, &b| {
        let (da, db) = (
            index.blocks[a].distance_squared(at),
            index.blocks[b].distance_squared(at),
        );
        da.total_cmp(&db).then(a.cmp(&b))
    })?;
    // The nearest so far: its distance squared, segment and how far along.
    let mut best: Option<(f64, usize, f64)> = None;
    let measure = |block: &Block, best: &mut Option<(f64, usize, f64)>| {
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
            let better = match *best {
                None => true,
                Some((d, j, _)) => distance < d || (distance == d && i < j),
            };
            if better {
                *best = Some((distance, i, raw));
            }
        }
    };
    measure(&index.blocks[first], &mut best);
    for (k, block) in index.blocks.iter().enumerate() {
        if k == first {
            continue;
        }
        // A hair of slack, so rounding never passes over the nearest.
        if best.is_some_and(|(d, ..)| block.distance_squared(at) > d * (1.0 + 1e-9) + 1e-9) {
            continue;
        }
        measure(block, &mut best);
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

/// A line with heights (X, Z seen from above) in blocks with boxes, as
/// [`PlanIndex`], for [`nearest_on`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineBlocks {
    blocks: Vec<(usize, usize, Vec2, Vec2)>,
}

impl LineBlocks {
    pub fn new(line: &[Vec3]) -> LineBlocks {
        let segments = line.len().saturating_sub(1);
        let size = ((segments as f64).sqrt().ceil() as usize).max(8);
        let blocks = (0..segments)
            .step_by(size)
            .map(|start| {
                let end = (start + size).min(segments);
                let (min, max) = line[start..=end].iter().fold(
                    (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                    |(min, max), p| {
                        let p = Vec2::new(p.x, p.z);
                        (min.min(p), max.max(p))
                    },
                );
                (start, end, min, max)
            })
            .collect();
        LineBlocks { blocks }
    }

    /// Whether every point of the line is at least `reach` from `at`, seen
    /// from above, told from its blocks' boxes alone (so `false` can still
    /// be so). `false` for a line with no segments.
    pub fn all_farther_than(&self, at: Vec2, reach: f32) -> bool {
        !self.blocks.is_empty()
            && self
                .blocks
                .iter()
                .all(|&(_, _, min, max)| (min - at).max(at - max).max(Vec2::ZERO).length() >= reach)
    }
}

/// What [`elevation::nearest_on`](crate::elevation::nearest_on) gives for
/// `line` (indexed by `blocks`) and `at`: how far, the line's height there,
/// the segment and how far along it; the first of equally near segments.
pub fn nearest_on(line: &[Vec3], blocks: &LineBlocks, at: Vec2) -> Option<(f32, f32, usize, f32)> {
    if line.len() < 2 {
        return crate::elevation::nearest_on(line, at);
    }
    let bound = |&(_, _, min, max): &(usize, usize, Vec2, Vec2)| {
        (min - at).max(at - max).max(Vec2::ZERO).length()
    };
    let first = (0..blocks.blocks.len()).min_by(|&a, &b| {
        bound(&blocks.blocks[a])
            .total_cmp(&bound(&blocks.blocks[b]))
            .then(a.cmp(&b))
    })?;
    let mut best: Option<(f32, f32, usize, f32)> = None;
    let measure = |(start, end, ..): (usize, usize, Vec2, Vec2),
                   best: &mut Option<(f32, f32, usize, f32)>| {
        for i in start..end {
            let (a, b) = (line[i], line[i + 1]);
            let (fa, fb) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
            let along = fb - fa;
            let t = if along.length_squared() > 1e-12 {
                ((at - fa).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = (fa + along * t).distance(at);
            let better = match *best {
                None => true,
                Some((bd, _, j, _)) => d < bd || (d == bd && i < j),
            };
            if better {
                *best = Some((d, a.y + (b.y - a.y) * t, i, t));
            }
        }
    };
    measure(blocks.blocks[first], &mut best);
    for (k, block) in blocks.blocks.iter().enumerate() {
        if k == first {
            continue;
        }
        // A hair of slack, so rounding never passes over the nearest.
        if best.is_some_and(|(d, ..)| bound(block) > d + 1e-3) {
            continue;
        }
        measure(*block, &mut best);
    }
    best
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
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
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
        let line: Vec<Vec3> = plan
            .iter()
            .enumerate()
            .map(|(i, p)| Vec3::new(p.x as f32, i as f32, p.y as f32))
            .collect();
        let blocks = LineBlocks::new(&line);
        for _ in 0..5000 {
            let at = Vec2::new(next() as f32 * 900.0 - 200.0, next() as f32 * 600.0 - 300.0);
            assert_eq!(
                super::nearest_on(&line, &blocks, at),
                crate::elevation::nearest_on(&line, at),
                "at {at}"
            );
        }
        // On a point shared by two segments, the first is taken.
        let got = nearest(&plan, &along, &index, plan[50]).unwrap();
        assert_eq!(
            got.segment,
            crate::junctions::nearest(&plan, &along, plan[50])
                .unwrap()
                .segment
        );
    }
}
