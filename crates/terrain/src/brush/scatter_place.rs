//! The Scatter pane's Single and Fill (the plan's step 11): one item where
//! a click is, and a palette's mix over a drawn outline, at its density,
//! with no brush stroke.

use axcenity_core::{FoliageInstance, SampleRect, TerrainData};
use glam::Vec2;

use super::Brush;
use super::MAX_FOLIAGE_PER_STAMP;
use super::scatter::{Scatter, ScatterItem, apply_scatter};
use crate::Placement;
use crate::noise::{Rng, mix};

/// Why [`place_one`] placed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPlaced {
    /// No item in the palette is on.
    NoItems,
    /// The spot is off the terrain.
    OffTerrain,
    /// The terrain has a hole there.
    Hole,
    /// It would stand in or grow into a part (Keep off parts).
    InPart,
}

impl NotPlaced {
    /// What to tell the user, in one short line.
    pub fn reason(self) -> &'static str {
        match self {
            NotPlaced::NoItems => "Turn on an item in the palette first",
            NotPlaced::OffTerrain => "Not on the terrain",
            NotPlaced::Hole => "There's a hole in the ground here",
            NotPlaced::InPart => "Inside a part (turn off Keep off parts to place it anyway)",
        }
    }
}

/// One of `scatter`'s items, picked by weight, standing at `at` (world X,
/// Z) on `data`, with its size and turn picked as a stroke picks them, by
/// `scatter.seed`. Spacing doesn't apply: it goes where it's put. Nothing
/// is added to `data`.
pub fn place_one(
    data: &TerrainData,
    placement: &Placement,
    scatter: &Scatter,
    at: Vec2,
) -> Result<FoliageInstance, NotPlaced> {
    let picks: Vec<&ScatterItem> = scatter.items.iter().filter(|i| i.places()).collect();
    let total: f32 = picks.iter().map(|item| item.weight).sum();
    if picks.is_empty() || total <= 0.0 {
        return Err(NotPlaced::NoItems);
    }
    let (size_x, size_z) = data.size();
    let grid = placement.to_grid(data, at.x, at.y);
    let inside = |v: f32, size: usize| v >= 0.0 && v <= (size.saturating_sub(1)) as f32;
    if !inside(grid.x, size_x) || !inside(grid.y, size_z) {
        return Err(NotPlaced::OffTerrain);
    }
    if data.hole_at(grid.x, grid.y) {
        return Err(NotPlaced::Hole);
    }
    let mut rng = Rng::new(mix(scatter.seed
        ^ u64::from(at.x.to_bits())
        ^ u64::from(at.y.to_bits()).rotate_left(32)));
    let roll = rng.next_f32() * total;
    let mut upto = 0.0;
    let item = picks
        .iter()
        .find(|item| {
            upto += item.weight;
            roll < upto
        })
        .copied()
        .unwrap_or(picks[picks.len() - 1]);
    let (turn, size) = (rng.next_f32(), rng.next_f32());
    let (low, high) = item.scale_range();
    let scale = low + size * (high - low);
    if let Some(keep_out) = &scatter.keep_out
        && let Some(ground) = placement.ground_y(data, at.x, at.y)
    {
        let reach = keep_out.reach(scale);
        let boxes = keep_out.near(at, at, reach);
        if keep_out.blocks(&boxes, (&item.source, scale), at, ground) {
            return Err(NotPlaced::InPart);
        }
    }
    Ok(super::scatter::instance(item, grid, turn, scale))
}

/// The cells whose corners are inside `outline` (world X, Z, either way
/// round) get `scatter`'s mix at its density, as a stroke over them
/// would: spacing, masks and Keep off parts as for a stroke. Returns the
/// samples it may have changed (empty when the outline is off the
/// terrain), which is the rect to record before calling it.
pub fn fill(
    data: &mut TerrainData,
    placement: &Placement,
    scatter: &Scatter,
    outline: &[Vec2],
) -> SampleRect {
    let rect = fill_rect(data, placement, outline);
    if rect.is_empty() || scatter.erase.is_some() {
        return SampleRect::default();
    }
    // Tiles small enough that a stamp's limit isn't reached.
    let cell = placement.cell_size(data);
    let per_cell = (scatter.density.max(0.0) * cell.x * cell.y).max(1e-6);
    let side = ((MAX_FOLIAGE_PER_STAMP as f32 * 0.8 / per_cell)
        .sqrt()
        .floor() as usize)
        .max(1);
    let brush = Brush {
        radius: 1.0e9,
        strength: 1.0,
        falloff: 0.0,
        ..Brush::default()
    };
    let mut z0 = rect.z0;
    while z0 < rect.z1 {
        let z1 = (z0 + side).min(rect.z1);
        let mut x0 = rect.x0;
        while x0 < rect.x1 {
            let x1 = (x0 + side).min(rect.x1);
            let tile = SampleRect::new(x0, z0, x1, z1);
            let mut weights = Vec::with_capacity((x1 - x0) * (z1 - z0));
            for z in z0..z1 {
                for x in x0..x1 {
                    let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
                    weights.push(if inside(outline, at) { 1.0 } else { 0.0 });
                }
            }
            if weights.iter().any(|&w| w > 0.0) {
                let middle = placement.to_world_xz(
                    data,
                    Vec2::new((x0 + x1) as f32 / 2.0, (z0 + z1) as f32 / 2.0),
                );
                apply_scatter(data, placement, &brush, tile, &weights, scatter, middle);
            }
            x0 = x1;
        }
        z0 = z1;
    }
    rect
}

/// The samples under `outline`'s bounding box.
pub fn fill_rect(data: &TerrainData, placement: &Placement, outline: &[Vec2]) -> SampleRect {
    if outline.len() < 3 {
        return SampleRect::default();
    }
    let (low, high) = outline.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(low, high), p| (low.min(*p), high.max(*p)),
    );
    super::footprint(
        data,
        placement,
        (low + high) / 2.0,
        (high - low).length() / 2.0,
    )
}

/// Whether `point` is inside the polygon `outline` (even-odd).
pub fn inside(outline: &[Vec2], point: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + n - 1) % n]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{FoliagePlant, FoliageProp, FoliageSource};
    use glam::Vec3;

    fn flat() -> (TerrainData, Placement) {
        // 2 units between samples, centered on the origin.
        let data = TerrainData::flat(65, 65, 0.2).unwrap();
        let placement = Placement {
            position: Vec3::ZERO,
            size: Vec3::new(128.0, 100.0, 128.0),
        };
        (data, placement)
    }

    fn scatter(items: Vec<ScatterItem>, density: f32) -> Scatter {
        Scatter {
            items,
            density,
            spacing: 0.0,
            erase: None,
            seed: 3,
            keep_out: None,
        }
    }

    fn rock() -> FoliageSource {
        FoliageSource::Prop(FoliageProp::Rock)
    }

    #[test]
    fn single_places_one_item_where_clicked_or_says_why_not() {
        let (mut data, placement) = flat();
        let palette = scatter(vec![ScatterItem::new(rock())], 1.0);
        let at = Vec2::new(10.0, -6.0);
        let one = place_one(&data, &placement, &palette, at).unwrap();
        assert_eq!(one.source, rock());
        let spot = placement.to_world_xz(&data, Vec2::new(one.x, one.z));
        assert!(spot.distance(at) < 1e-3, "{spot} for {at}");
        // The same click places the same item; nothing is added to the data.
        assert_eq!(place_one(&data, &placement, &palette, at), Ok(one));
        assert!(data.foliage().is_empty());

        let off = ScatterItem {
            enabled: false,
            ..ScatterItem::new(rock())
        };
        let none = scatter(vec![off], 1.0);
        assert_eq!(
            place_one(&data, &placement, &none, at),
            Err(NotPlaced::NoItems)
        );
        assert_eq!(
            place_one(&data, &placement, &palette, Vec2::new(90.0, 0.0)),
            Err(NotPlaced::OffTerrain)
        );
        let grid = placement.to_grid(&data, at.x, at.y);
        let (x, z) = (grid.x.floor() as usize, grid.y.floor() as usize);
        let size_x = data.size().0;
        data.holes_mut_in(SampleRect::new(x, z, x + 1, z + 1))[z * size_x + x] = true;
        assert_eq!(
            place_one(&data, &placement, &palette, at),
            Err(NotPlaced::Hole)
        );

        // Keep off parts: a box over the spot.
        let ground = placement.ground_y(&data, 30.0, 30.0).unwrap();
        let kept = Scatter {
            keep_out: Some(crate::keep_out::KeepOut {
                boxes: vec![crate::keep_out::PartBox::new(
                    Vec3::new(30.0, ground + 2.0, 30.0),
                    glam::Quat::IDENTITY,
                    Vec3::splat(3.0),
                )],
                sizes: Vec::new(),
            }),
            ..palette.clone()
        };
        assert_eq!(
            place_one(&data, &placement, &kept, Vec2::new(30.0, 30.0)),
            Err(NotPlaced::InPart)
        );
        assert!(place_one(&data, &placement, &kept, Vec2::new(-30.0, 30.0)).is_ok());
    }

    #[test]
    fn fill_covers_only_the_outline_at_the_palettes_density() {
        let (mut data, placement) = flat();
        let grass = FoliageSource::Plant(FoliagePlant::Grass);
        let palette = scatter(
            vec![ScatterItem::new(grass.clone()), ScatterItem::new(rock())],
            0.5,
        );
        // A triangle 40 by 40: 800 square units.
        let outline = [
            Vec2::new(-20.0, -20.0),
            Vec2::new(20.0, -20.0),
            Vec2::new(-20.0, 20.0),
        ];
        let rect = fill(&mut data, &placement, &palette, &outline);
        assert!(!rect.is_empty());
        let placed = data.foliage();
        let count = placed.len() as f32;
        assert!(
            (300.0..=500.0).contains(&count),
            "{count} items in 800 square units at 0.5"
        );
        for instance in placed {
            let at = placement.to_world_xz(&data, Vec2::new(instance.x, instance.z));
            // Within a cell of the outline.
            let near = inside(&outline, at)
                || [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
                    .iter()
                    .any(|d| inside(&outline, at + *d * 2.0));
            assert!(near, "{at} is outside the outline");
        }
        assert!(placed.iter().any(|i| i.source == grass));
        assert!(placed.iter().any(|i| i.source == rock()));
        // Fewer than three points fill nothing.
        let (mut empty, _) = flat();
        assert!(fill(&mut empty, &placement, &palette, &outline[..2]).is_empty());
        assert!(empty.foliage().is_empty());
    }

    #[test]
    fn inside_is_even_odd_and_either_way_round() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(0.0, 4.0),
        ];
        let mut back = square;
        back.reverse();
        for outline in [&square[..], &back[..]] {
            assert!(inside(outline, Vec2::new(2.0, 2.0)));
            assert!(!inside(outline, Vec2::new(5.0, 2.0)));
            assert!(!inside(outline, Vec2::new(2.0, -1.0)));
        }
    }
}
