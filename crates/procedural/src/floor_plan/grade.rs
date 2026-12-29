//! The ground under a floor plan (building realism fixes, item 1): the
//! terrain's height sampled on a grid round the plan's walls, on the
//! plan (heights from the plan's floor), so what reaches down to the
//! ground (the foundation, downspouts, porches) reaches the real ground on a slope
//! instead of the plan's own flat ground. Terrain counts, and so does an
//! anchored part laid as ground (a baseplate, a slab: `Obstacles::grounds`,
//! never a generator's own pieces) under the plan's floor, so a house the
//! editor set a step up off a baseplate (its floors lifted 0.25) reaches
//! down to the baseplate. Where neither is under it, the plan's own
//! ground stands.
//!
//! `Generators::update` samples each plan once a call (`lib.rs`
//! `plan_entry`, which hashes [`Grade::key`] with the plan's inputs, so
//! the house is made again only when the ground under it changes) and
//! hands the grade to what it makes ([`Plan::grade`]).

use super::*;
use crate::obstacles::Obstacle;

/// Units round the walls the ground is sampled (past the eaves, where
/// downspouts come down).
const REACH: f32 = 6.0;
/// The most samples along a side; a bigger plan is sampled further apart.
const MOST_SAMPLES: usize = 48;
/// Units between samples, at least.
const STEP: f32 = 1.0;
/// Units past a porch's depth its steps may reach, sampled too.
const PORCH_STEPS: f32 = 8.0;

/// Terrains and where they are, as [`Grade::terrains`] reads them.
pub type Terrains = Vec<(
    axcenity_terrain::Placement,
    std::sync::Arc<axcenity_core::TerrainData>,
)>;

/// The ground's height under a plan, sampled on a grid on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Grade {
    /// The grid's first sample, on the plan.
    min: Vec2,
    step: f32,
    across: usize,
    deep: usize,
    /// Heights from the plan's floor, X fastest; `None` off any terrain.
    heights: Vec<Option<f32>>,
}

impl Grade {
    /// The Workspace's terrains, which [`Grade::sample`] samples: read
    /// once for every plan.
    pub fn terrains(world: &World) -> Terrains {
        world
            .all_below(world.workspace(), |class| class == ClassName::Terrain)
            .into_iter()
            .filter_map(|id| {
                let placement = world.get(id).and_then(axcenity_terrain::Placement::of)?;
                Some((placement, world.terrain(id)?.clone()))
            })
            .collect()
    }

    /// The `terrains` under `plan`'s walls, or `None` if there are no
    /// walls or no terrain under any of the samples.
    pub fn sample(plan: &Plan, terrains: &Terrains) -> Option<Grade> {
        Self::sample_on(plan, terrains, &[])
    }

    /// The ground under `plan`'s walls: the higher of the `terrains` and
    /// the tops of the ground `parts` (`Obstacles::grounds`) under the
    /// plan's floor at each sample, or `None` if there are no walls or
    /// neither is under any of the samples.
    pub fn sample_on(plan: &Plan, terrains: &Terrains, parts: &[Obstacle]) -> Option<Grade> {
        // Round the porches too, out past their steps.
        let porches = plan.porches.iter().flat_map(|porch| {
            let reach = Vec2::splat(porch.depth + PORCH_STEPS);
            [porch.start, porch.end]
                .into_iter()
                .flat_map(move |p| [p - reach, p + reach])
        });
        // And along its fences, out round the plot.
        let fences = plan
            .fences
            .iter()
            .flat_map(|fence| [fence.start, fence.end]);
        let ends = plan
            .walls
            .iter()
            .flat_map(|wall| [wall.start, wall.end])
            .chain(porches)
            .chain(fences);
        let span = ends.fold(None, |span: Option<(Vec2, Vec2)>, p| {
            Some(span.map_or((p, p), |(low, high)| (low.min(p), high.max(p))))
        })?;
        let floor = plan.settings.origin.y;
        // Only the parts under the sampled span (seen from above).
        let corners = [
            span.0 - Vec2::splat(REACH),
            span.1 + Vec2::splat(REACH),
            Vec2::new(span.0.x - REACH, span.1.y + REACH),
            Vec2::new(span.1.x + REACH, span.0.y - REACH),
        ]
        .map(|p| plan.to_world(p, 0.0));
        let (low, high) = corners.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), c| (low.min(Vec2::new(c.x, c.z)), high.max(Vec2::new(c.x, c.z))),
        );
        let near: Vec<&Obstacle> = parts
            .iter()
            .filter(|part| part.overlaps(low, high, 0.0))
            .collect();
        // Just over the floor, so a part the floor stands on counts but
        // nothing standing on it does.
        let above = floor + 0.01;
        Self::sample_with(
            span,
            |p| plan.to_world(p, 0.0),
            |x, z| {
                terrains
                    .iter()
                    .filter_map(|(placement, data)| placement.ground_y(data, x, z))
                    .chain(
                        near.iter()
                            .filter_map(|part| part.top_under(Vec2::new(x, z), above)),
                    )
                    .reduce(f32::max)
                    .map(|y| y - floor)
            },
        )
    }

    /// The grid round `(low, high)` (the walls' span on the plan), each
    /// sample put in the world by `to_world` and measured by `ground`
    /// (world X and Z to a height from the plan's floor).
    fn sample_with(
        (low, high): (Vec2, Vec2),
        to_world: impl Fn(Vec2) -> Vec3,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Option<Grade> {
        let (min, max) = (low - Vec2::splat(REACH), high + Vec2::splat(REACH));
        let size = max - min;
        let step = (size.max_element() / (MOST_SAMPLES - 1) as f32).max(STEP);
        let across = (size.x / step).ceil() as usize + 1;
        let deep = (size.y / step).ceil() as usize + 1;
        let mut heights = Vec::with_capacity(across * deep);
        for j in 0..deep {
            for i in 0..across {
                let at = to_world(min + Vec2::new(i as f32, j as f32) * step);
                heights.push(ground(at.x, at.z));
            }
        }
        heights.iter().any(Option::is_some).then_some(Grade {
            min,
            step,
            across,
            deep,
            heights,
        })
    }

    fn height(&self, i: usize, j: usize) -> Option<f32> {
        self.heights[j.min(self.deep - 1) * self.across + i.min(self.across - 1)]
    }

    /// The ground's height under `at` (on the plan), blended between the
    /// samples round it that are on terrain; `None` off it.
    pub fn at(&self, at: Vec2) -> Option<f32> {
        let grid = ((at - self.min) / self.step).max(Vec2::ZERO);
        let (i, j) = (grid.x.floor() as usize, grid.y.floor() as usize);
        let (fx, fz) = (grid.x - i as f32, grid.y - j as f32);
        let mut sum = 0.0;
        let mut weights = 0.0;
        for (di, dj, weight) in [
            (0, 0, (1.0 - fx) * (1.0 - fz)),
            (1, 0, fx * (1.0 - fz)),
            (0, 1, (1.0 - fx) * fz),
            (1, 1, fx * fz),
        ] {
            if let Some(height) = self.height(i + di, j + dj) {
                sum += height * weight;
                weights += weight;
            }
        }
        (weights > 1e-6).then(|| sum / weights)
    }

    /// The lowest ground under any of `points` or between them (every
    /// sample in the box round them), `None` if none of it is on terrain.
    pub fn lowest_under(&self, points: &[Vec2]) -> Option<f32> {
        let (low, high) = points.iter().fold(None, |span: Option<(Vec2, Vec2)>, &p| {
            Some(span.map_or((p, p), |(low, high)| (low.min(p), high.max(p))))
        })?;
        let first = ((low - self.min) / self.step).floor().max(Vec2::ZERO);
        let last = ((high - self.min) / self.step).ceil();
        let samples = (first.y as usize..=last.y as usize).flat_map(|j| {
            (first.x as usize..=last.x as usize).filter_map(move |i| self.height(i, j))
        });
        points
            .iter()
            .filter_map(|&p| self.at(p))
            .chain(samples)
            .reduce(f32::min)
    }

    /// The samples to a hundredth of a unit, for hashing: ground that
    /// moves less than that doesn't make the house again.
    pub fn key(&self) -> Vec<Option<i32>> {
        self.heights
            .iter()
            .map(|height| height.map(|h| (h * 100.0).round() as i32))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan whose one wall runs from (0, 0) to (20, 0), its floor at
    /// world Y 10 with nothing turned, sampled by `ground` (world Y).
    fn sampled(ground: impl Fn(f32, f32) -> Option<f32>) -> Option<Grade> {
        let span = (Vec2::ZERO, Vec2::new(20.0, 0.0));
        let to_world = |p: Vec2| Vec3::new(p.x, 10.0, p.y);
        Grade::sample_with(span, to_world, |x, z| ground(x, z).map(|y| y - 10.0))
    }

    #[test]
    fn the_ground_is_measured_from_the_floor_and_its_lowest_found_between_corners() {
        // Ground falling 0.5 a unit towards +X, 9 under the plan's start.
        let grade = sampled(|x, _| Some(9.0 - x * 0.5)).unwrap();
        assert!((grade.at(Vec2::ZERO).unwrap() + 1.0).abs() < 1e-4);
        assert!((grade.at(Vec2::new(20.0, 0.0)).unwrap() + 11.0).abs() < 1e-4);
        // Between the ends, the lowest is at the low end.
        let lowest = grade.lowest_under(&[Vec2::new(0.0, -1.0), Vec2::new(20.0, 1.0)]);
        assert!((lowest.unwrap() + 11.0).abs() < 0.6, "{lowest:?}");
    }

    #[test]
    fn off_the_terrain_there_is_no_grade() {
        assert_eq!(sampled(|_, _| None), None);
        // Half on it: the samples on it count, the rest don't.
        let grade = sampled(|x, _| (x < 10.0).then_some(7.0)).unwrap();
        assert!((grade.at(Vec2::ZERO).unwrap() + 3.0).abs() < 1e-4);
        assert_eq!(grade.at(Vec2::new(24.0, 0.0)), None);
    }
}
