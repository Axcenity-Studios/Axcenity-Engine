//! Sculpting and painting brushes.
//!
//! A brush stroke is a series of stamps: [`Stroke`] spaces them evenly
//! along the mouse's path (so a fast drag leaves no gaps) and repeats them
//! while the mouse is held still. Each stamp ([`apply`]) changes only the
//! samples under the brush and returns that rectangle, so whatever draws
//! the terrain rebuilds only those chunks.
//!
//! [`EditRecorder`] keeps a copy of each chunk the first time a stroke
//! changes it, so the whole stroke undoes as one step without copying the
//! whole terrain. Scatter stamps (`brush/scatter.rs`) place a palette's
//! plants, props and models the same way.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_core::{
    CHUNK_CELLS, GrassWeights, MAX_GRASS_TYPES, MAX_TERRAIN_LAYERS, PaintWeights, SampleRect,
    TerrainData, TerrainRegion,
};
use glam::{Vec2, Vec3};

use crate::Placement;
use crate::noise::{Noise, smoothstep};

mod scatter;
mod scatter_mask;
mod scatter_place;
pub use scatter::{MAX_ITEM_SCALE, MIN_ITEM_SCALE, Scatter, ScatterErase, ScatterItem, shares};
pub use scatter_mask::{
    HEIGHT_FADE, MOISTURE_REACH, NOISE_SCALE, OPEN_HEIGHT, SLOPE_FADE, ScatterMask, WET_RELIEF,
    wetness,
};
pub use scatter_place::{
    NotPlaced, fill as scatter_fill, fill_rect as scatter_fill_rect, place_one as scatter_one,
};

/// How much Raise, Lower and Sculpt move the ground in one stamp at full
/// strength, for a brush of radius 1; see [`raise_per_stamp`].
const RAISE_PER_STAMP: f32 = 0.05;

/// Units Raise, Lower and Sculpt move the ground in one stamp at full
/// strength with a brush of `radius`. It grows with the square root of the
/// radius, not the radius, so a big brush shapes a broad hill without
/// shooting to the terrain's top: a 90-unit brush at the default strength
/// once lifted about 45 units a second held still.
pub fn raise_per_stamp(radius: f32) -> f32 {
    RAISE_PER_STAMP * radius.max(0.01).sqrt()
}
/// How far Flatten and Smooth go in one stamp at full strength.
pub const BLEND_PER_STAMP: f32 = 0.5;
/// The most stamps one call to [`Stroke::advance`] makes, so a huge jump
/// (the mouse leaving and coming back far away) can't freeze the editor.
const MAX_STAMPS_PER_STEP: usize = 64;
/// The most plants or props one Scatter stamp adds, so a huge cell or a
/// high density can't freeze the editor.
const MAX_FOLIAGE_PER_STAMP: usize = 256;

/// How the brush's edge fades, from its inner part to its rim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// An S curve: gentle at both ends.
    #[default]
    Smooth,
    Linear,
    /// Falls quickly past the inner part, for pointed shapes.
    Sharp,
    /// Stays strong almost to the rim.
    Soft,
}

impl Curve {
    pub const ALL: [Curve; 4] = [Curve::Smooth, Curve::Linear, Curve::Sharp, Curve::Soft];

    pub fn label(self) -> &'static str {
        match self {
            Curve::Smooth => "Smooth",
            Curve::Linear => "Linear",
            Curve::Sharp => "Sharp",
            Curve::Soft => "Soft",
        }
    }

    /// `u` from 0 (the rim) to 1 (the inner part) as a weight.
    fn shape(self, u: f32) -> f32 {
        match self {
            Curve::Smooth => smoothstep(0.0, 1.0, u),
            Curve::Linear => u,
            Curve::Sharp => u * u,
            Curve::Soft => u.sqrt(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Circle,
    Square,
}

/// Stamps mirrored across the terrain's middle too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Symmetry {
    #[default]
    None,
    /// Mirrored left to right (across the line along Z through the middle).
    X,
    /// Mirrored front to back.
    Z,
    /// Mirrored both ways: four stamps.
    Both,
}

impl Symmetry {
    pub const ALL: [Symmetry; 4] = [Symmetry::None, Symmetry::X, Symmetry::Z, Symmetry::Both];

    pub fn label(self) -> &'static str {
        match self {
            Symmetry::None => "None",
            Symmetry::X => "Mirror X",
            Symmetry::Z => "Mirror Z",
            Symmetry::Both => "Mirror both",
        }
    }
}

/// The brush's size and feel, shared by every tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    /// Units from the middle to the rim.
    pub radius: f32,
    /// 0 to 1.
    pub strength: f32,
    /// 0 to 1: how much of the radius fades out (0 is a hard edge).
    pub falloff: f32,
    pub curve: Curve,
    pub shape: Shape,
    /// The distance between stamps along a stroke, as a fraction of the radius.
    pub spacing: f32,
    pub symmetry: Symmetry,
    /// Only change ground between these heights (units above the
    /// terrain's bottom); Raise and Lower also stop at them.
    pub height_limits: Option<(f32, f32)>,
    /// Only change ground whose slope (degrees) is between these.
    pub slope_limits: Option<(f32, f32)>,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            radius: 12.0,
            strength: 0.5,
            falloff: 0.6,
            curve: Curve::Smooth,
            shape: Shape::Circle,
            spacing: 0.25,
            symmetry: Symmetry::None,
            height_limits: None,
            slope_limits: None,
        }
    }
}

impl Brush {
    /// How strongly the brush acts `offset` units (X, Z) from its middle:
    /// 1 inside the inner part, fading to 0 at the rim.
    pub fn weight(&self, offset: Vec2) -> f32 {
        let radius = self.radius.max(0.01);
        let distance = match self.shape {
            Shape::Circle => offset.length(),
            Shape::Square => offset.x.abs().max(offset.y.abs()),
        } / radius;
        if distance >= 1.0 {
            return 0.0;
        }
        let falloff = self.falloff.clamp(0.0, 1.0);
        let inner = 1.0 - falloff;
        if distance <= inner || falloff == 0.0 {
            return 1.0;
        }
        self.curve.shape(1.0 - (distance - inner) / falloff)
    }

    /// Units between stamps.
    pub fn spacing_studs(&self) -> f32 {
        (self.radius * self.spacing.clamp(0.02, 2.0)).max(0.05)
    }
}

/// Sculpt's shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SculptMode {
    /// Raises rounded hills.
    #[default]
    Hill,
    /// Digs rounded hollows.
    Basin,
    /// Raises a sharp crest along the stroke.
    Ridge,
    /// Cuts a V-shaped valley along the stroke.
    Valley,
    /// Pulls the ground into flat steps `step` units apart, making cliffs.
    Terrace,
}

impl SculptMode {
    pub const ALL: [SculptMode; 5] = [
        SculptMode::Hill,
        SculptMode::Basin,
        SculptMode::Ridge,
        SculptMode::Valley,
        SculptMode::Terrace,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SculptMode::Hill => "Hill",
            SculptMode::Basin => "Basin",
            SculptMode::Ridge => "Ridge",
            SculptMode::Valley => "Valley",
            SculptMode::Terrace => "Terrace",
        }
    }
}

/// Which way Flatten may move the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlattenMode {
    #[default]
    Both,
    /// Only fills in what's below the target.
    RaiseOnly,
    /// Only cuts away what's above it.
    LowerOnly,
}

impl FlattenMode {
    pub const ALL: [FlattenMode; 3] = [
        FlattenMode::Both,
        FlattenMode::RaiseOnly,
        FlattenMode::LowerOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FlattenMode::Both => "Both ways",
            FlattenMode::RaiseOnly => "Raise only",
            FlattenMode::LowerOnly => "Lower only",
        }
    }
}

/// The built-in stamp shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StampShape {
    #[default]
    Mountain,
    Crater,
    Plateau,
    Ridge,
    Depression,
}

impl StampShape {
    pub const ALL: [StampShape; 5] = [
        StampShape::Mountain,
        StampShape::Crater,
        StampShape::Plateau,
        StampShape::Ridge,
        StampShape::Depression,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StampShape::Mountain => "Mountain",
            StampShape::Crater => "Crater",
            StampShape::Plateau => "Plateau",
            StampShape::Ridge => "Ridge",
            StampShape::Depression => "Depression",
        }
    }

    /// The shape's height at (`u`, `v`), each -1 to 1 across the stamp,
    /// from about -1 to 1.
    pub fn height(self, u: f32, v: f32) -> f32 {
        let r = (u * u + v * v).sqrt();
        match self {
            StampShape::Mountain => {
                // A peak with a few shoulders, the same every time.
                let shoulders = Noise::new(11).fbm(u * 2.5, v * 2.5, 3, 0.5, 2.0) * 0.25;
                ((1.0 - r).max(0.0).powf(1.6) * (1.0 + shoulders)).max(0.0)
            }
            StampShape::Crater => {
                // A bowl below the ground with a raised rim at 0.75.
                let rim = (-((r - 0.75) / 0.15).powi(2)).exp() * 0.6;
                let bowl = -(1.0 - smoothstep(0.0, 0.8, r)) * 0.8;
                (rim + bowl) * (1.0 - smoothstep(0.9, 1.0, r))
            }
            StampShape::Plateau => 1.0 - smoothstep(0.55, 0.95, r),
            StampShape::Ridge => {
                let across = 1.0 - (v.abs() * 2.5).min(1.0);
                let along = 1.0 - smoothstep(0.6, 1.0, u.abs());
                across.powf(1.5) * along
            }
            StampShape::Depression => -(1.0 - smoothstep(0.2, 1.0, r)),
        }
    }
}

/// A heightmap image used as a stamp: values from 0 to 1, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct StampImage {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl StampImage {
    /// The value at (`u`, `v`), each -1 to 1 across the image, blended.
    fn sample(&self, u: f32, v: f32) -> f32 {
        let x = ((u + 1.0) / 2.0 * (self.width - 1) as f32).clamp(0.0, (self.width - 1) as f32);
        let y = ((v + 1.0) / 2.0 * (self.height - 1) as f32).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let at = |x: usize, y: usize| self.values[y * self.width + x];
        let (tx, ty) = (x - x0 as f32, y - y0 as f32);
        let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
        let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
        top + (bottom - top) * ty
    }
}

/// How a stamp combines with the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StampMode {
    /// Adds the shape's height.
    #[default]
    Add,
    /// Raises the ground to the shape where it's below it.
    Max,
    /// Lowers the ground to the shape where it's above it.
    Min,
}

impl StampMode {
    pub const ALL: [StampMode; 3] = [StampMode::Add, StampMode::Max, StampMode::Min];

    pub fn label(self) -> &'static str {
        match self {
            StampMode::Add => "Add",
            StampMode::Max => "Raise to",
            StampMode::Min => "Lower to",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub shape: StampShape,
    /// A heightmap image instead of `shape`.
    pub image: Option<Arc<StampImage>>,
    /// Degrees around the up axis.
    pub rotation: f32,
    /// Units at the shape's highest point (negative digs).
    pub height: f32,
    pub mode: StampMode,
}

impl Default for Stamp {
    fn default() -> Self {
        Self {
            shape: StampShape::Mountain,
            image: None,
            rotation: 0.0,
            height: 24.0,
            mode: StampMode::Add,
        }
    }
}

/// How painting puts a layer down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintMode {
    /// Blends toward the layer, more with each stamp.
    #[default]
    Blend,
    /// Puts the layer down fully wherever the brush reaches.
    Replace,
}

/// What one stamp does.
#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    Raise,
    Lower,
    /// Evens out bumps, a few samples across at a time, so large shapes stay.
    Smooth,
    /// Moves the ground toward `target` (world Y).
    Flatten {
        target: f32,
        mode: FlattenMode,
    },
    Sculpt {
        mode: SculptMode,
        /// Terrace's step, in units.
        step: f32,
    },
    /// Adds bumps from noise `scale` units across, up to `amplitude` units
    /// (negative turns them upside down).
    Noise {
        amplitude: f32,
        scale: f32,
        seed: u64,
    },
    Stamp(Stamp),
    /// Paints layer `layer`. Layers marked in `locked` keep their paint.
    Paint {
        layer: usize,
        mode: PaintMode,
        locked: [bool; MAX_TERRAIN_LAYERS],
    },
    /// Takes paint away, back to the automatic rules.
    Erase {
        locked: [bool; MAX_TERRAIN_LAYERS],
    },
    /// Places a weighted mix of a palette's items as painted foliage, or
    /// erases them (see [`Scatter`]).
    Scatter(Scatter),
    /// Cuts the cells under the brush out of the surface (procedural
    /// worlds PW7), or fills them back in when `fill` is set.
    Holes {
        fill: bool,
    },
    /// Fills the cells under the brush with water whose surface rests at
    /// `level` (world Y), or takes it away when `erase` is set. With `dig`
    /// over 0 it digs a pond that deep under the water first (see
    /// [`dig_pond`]) and fills only the cells whose ground dips under the
    /// water, so the water's edge is where it meets the bank. Erasing with
    /// `dig` over 0, `level` is the water's: it fills the ground back in
    /// (see [`fill_pond`]) and takes the water from the cells now over it.
    Water {
        level: f32,
        erase: bool,
        dig: f32,
    },
    /// Paints grass type `slot` (0-based, see `core::GrassWeights`),
    /// taking from the other types so they never add up to more than
    /// the whole ground. With `erase`, takes it away instead: only `slot`,
    /// or every type when `all` is set.
    ///
    /// Painting also brings back grass thinned there by hand, and erasing
    /// every type takes away all the grass there, also the grass a
    /// GrassLayer grows over a whole TerrainLayer (see
    /// `core::TerrainData::thinned`).
    Grass {
        slot: usize,
        erase: bool,
        all: bool,
    },
    /// Thins whatever grass grows under the brush, of every type, until
    /// `leave` of it (0 to 1) is left: 0 takes it all away, 1 brings back
    /// all of it.
    Thin {
        leave: f32,
    },
}

impl Operation {
    /// True for operations that change heights (the rest change paint or foliage).
    pub fn sculpts(&self) -> bool {
        !matches!(
            self,
            Operation::Paint { .. }
                | Operation::Erase { .. }
                | Operation::Scatter(_)
                | Operation::Holes { .. }
                | Operation::Water { .. }
                | Operation::Grass { .. }
                | Operation::Thin { .. }
        )
    }
}

/// Applies one stamp of `operation` at `center` (world), and its mirror
/// images, and returns the samples it changed.
pub fn apply(
    data: &mut TerrainData,
    placement: &Placement,
    brush: &Brush,
    operation: &Operation,
    center: Vec3,
) -> SampleRect {
    let mut changed = SampleRect::default();
    for (center, flip) in mirrored(placement, brush.symmetry, center) {
        let rect = apply_one(data, placement, brush, operation, center, flip);
        changed = changed.union(rect);
    }
    changed
}

/// `center` and its mirror images, each with whether it's flipped (for a
/// stamp's turn).
fn mirrored(placement: &Placement, symmetry: Symmetry, center: Vec3) -> Vec<(Vec3, bool)> {
    let middle = placement.position;
    let flip_x = Vec3::new(2.0 * middle.x - center.x, center.y, center.z);
    let flip_z = Vec3::new(center.x, center.y, 2.0 * middle.z - center.z);
    let flip_both = Vec3::new(flip_x.x, center.y, flip_z.z);
    match symmetry {
        Symmetry::None => vec![(center, false)],
        Symmetry::X => vec![(center, false), (flip_x, true)],
        Symmetry::Z => vec![(center, false), (flip_z, true)],
        Symmetry::Both => vec![
            (center, false),
            (flip_x, true),
            (flip_z, true),
            (flip_both, false),
        ],
    }
}

/// The samples one stamp at `center` may change: its footprint and its
/// mirror images' (see [`Brush::symmetry`]).
pub fn affected_rects(
    data: &TerrainData,
    placement: &Placement,
    brush: &Brush,
    center: Vec3,
) -> Vec<SampleRect> {
    mirrored(placement, brush.symmetry, center)
        .into_iter()
        .map(|(center, _)| footprint(data, placement, Vec2::new(center.x, center.z), brush.radius))
        .collect()
}

/// The samples within `radius` units of `center` (X, Z), on the grid.
pub fn footprint(
    data: &TerrainData,
    placement: &Placement,
    center: Vec2,
    radius: f32,
) -> SampleRect {
    let (size_x, size_z) = data.size();
    let cell = placement.cell_size(data);
    let grid = placement.to_grid(data, center.x, center.y);
    let reach = Vec2::new(radius / cell.x, radius / cell.y);
    let low = (grid - reach).floor();
    let high = (grid + reach).ceil() + Vec2::ONE;
    let clamp = |value: f32, size: usize| value.clamp(0.0, size as f32) as usize;
    SampleRect::new(
        clamp(low.x, size_x),
        clamp(low.y, size_z),
        clamp(high.x, size_x),
        clamp(high.y, size_z),
    )
}

/// How steeply a dug pond's bank rises out of its water, in units up a
/// unit across, at its waterline.
pub const POND_BANK: f32 = 0.4;

/// How far under the ground where a stroke starts a dug pond's water
/// stands, on a terrain whose samples are `cell` units apart: far enough
/// that the bank's slope carries on a whole sample out from the waterline
/// before it meets the ground. The ground's triangles then join samples
/// on the same slope across the waterline, so the water's edge is where
/// the bank's circle is; with the ground's flat edge within a sample of it
/// (2026-12-31: 0.3 under it), each triangle cut it at its own place and
/// the waterline went in steps and notches.
pub fn pond_below(cell: f32) -> f32 {
    POND_BANK * cell * 1.25
}

/// Digs a pond about `dig` units deep under water at `level` (world Y),
/// its waterline on the circle of the brush at `center` (X, Z): each
/// sample's ground is lowered, never raised, to a bank that rises at
/// [`POND_BANK`] out of the water until it meets the ground and falls at
/// that slope into it, levelling out toward `dig` under the water. The
/// water's flat surface then cuts a bank of one slope on the brush's
/// circle, so its edge is as round as the brush and the bank's wet band
/// follows it (2026-12-30 beginner's walk: the Lake brush laid water 3
/// units over flat ground in whole cells, so from above a pond was a
/// stepped octagon with a raised side). Returns the samples it changed.
fn dig_pond(
    data: &mut TerrainData,
    placement: &Placement,
    brush: &Brush,
    center: Vec3,
    level: f32,
    dig: f32,
) -> SampleRect {
    let radius = brush.radius.max(0.01);
    let center_xz = Vec2::new(center.x, center.z);
    // Out past the circle as far as the bank can rise before it's over
    // the ground at the stroke, and a sample more.
    let cell = placement.cell_size(data).max_element();
    let rise = (center.y - level).max(0.0) + cell * POND_BANK;
    let rect = footprint(data, placement, center_xz, radius + rise / POND_BANK);
    let (size_x, _) = data.size();
    let dig = dig.max(0.01);
    let mut changes = Vec::new();
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let offset = placement.to_world_xz(data, Vec2::new(x as f32, z as f32)) - center_xz;
            let distance = match brush.shape {
                Shape::Circle => offset.length(),
                Shape::Square => offset.x.abs().max(offset.y.abs()),
            };
            // How far inside the circle; outside, the bank over the water.
            let inside = radius - distance;
            let under = if inside > 0.0 {
                // At POND_BANK at the waterline, easing toward `dig`.
                dig * (1.0 - (-POND_BANK * inside / dig).exp())
            } else {
                POND_BANK * inside
            };
            let floor = placement.height_of(level - under).clamp(0.0, 1.0);
            if floor < data.heights()[z * size_x + x] {
                changes.push((x, z, floor));
            }
        }
    }
    let Some(changed) = changes
        .iter()
        .fold(None, |bounds: Option<SampleRect>, &(x, z, _)| {
            let one = SampleRect::new(x, z, x + 1, z + 1);
            Some(bounds.map_or(one, |bounds| bounds.union(one)))
        })
    else {
        return SampleRect::default();
    };
    // What the ground was, the first time a pond was dug there, so taking
    // its water away fills back only this.
    let before: Vec<(u32, f32)> = changes
        .iter()
        .map(|&(x, z, _)| ((z * size_x + x) as u32, data.heights()[z * size_x + x]))
        .collect();
    let undug = data.undug_mut();
    for (index, height) in before {
        undug.entry(index).or_insert(height);
    }
    let heights = data.heights_mut_in(changed);
    for (x, z, floor) in changes {
        heights[z * size_x + x] = floor;
    }
    changed
}

/// Fills a dug pond back in where Shift takes its water at `level` (world
/// Y) away under the brush at `center`: each sample's ground is raised,
/// never lowered, to a bank that rises at [`POND_BANK`] from the water on
/// the brush's circle to the ground a pond is dug from
/// ([`pond_below`] over the water), and carries on down into the water
/// outside it as far as the pond's bed, but only where the Lake brush dug
/// and never over the ground as it was before
/// ([`TerrainData::undug`]): a hollow shaped by hand comes back as it was.
/// So what the brush dug and is taken away is land, and the water left
/// meets it in a round waterline, as a dug pond's does
/// (2026-12-31: taking water away left its dug hollow, a dry pit under the
/// lake's level that a river drawn later filled). Returns the samples it
/// changed.
fn fill_pond(
    data: &mut TerrainData,
    placement: &Placement,
    brush: &Brush,
    center: Vec3,
    level: f32,
) -> SampleRect {
    let radius = brush.radius.max(0.01);
    let center_xz = Vec2::new(center.x, center.z);
    let cell = placement.cell_size(data).max_element();
    let top = level + pond_below(cell);
    let (size_x, _) = data.size();
    // Out past the circle as far as the bank can fall to the lowest
    // ground under the brush.
    let under = footprint(data, placement, center_xz, radius);
    let mut lowest = top;
    for z in under.z0..under.z1 {
        for x in under.x0..under.x1 {
            lowest = lowest.min(placement.world_y(data.heights()[z * size_x + x]));
        }
    }
    let reach = radius + (top - lowest) / POND_BANK + cell;
    let rect = footprint(data, placement, center_xz, reach);
    let mut changes = Vec::new();
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let offset = placement.to_world_xz(data, Vec2::new(x as f32, z as f32)) - center_xz;
            let distance = match brush.shape {
                Shape::Circle => offset.length(),
                Shape::Square => offset.x.abs().max(offset.y.abs()),
            };
            let index = z * size_x + x;
            let Some(&undug) = data.undug().get(&(index as u32)) else {
                continue;
            };
            let bank = (level + POND_BANK * (radius - distance)).min(top);
            let raised = placement.height_of(bank).clamp(0.0, 1.0).min(undug);
            if raised > data.heights()[index] {
                changes.push((x, z, raised));
            }
        }
    }
    let Some(changed) = changes
        .iter()
        .fold(None, |bounds: Option<SampleRect>, &(x, z, _)| {
            let one = SampleRect::new(x, z, x + 1, z + 1);
            Some(bounds.map_or(one, |bounds| bounds.union(one)))
        })
    else {
        return SampleRect::default();
    };
    // What it was stays kept: an undo of this puts the hollow back, and
    // taking the water again must fill it again.
    let heights = data.heights_mut_in(changed);
    for (x, z, raised) in changes {
        heights[z * size_x + x] = raised;
    }
    changed
}

/// Whether cell (`x`, `z`) has a corner whose ground is under `level` (a
/// height from 0 to 1).
fn dips_under(data: &TerrainData, x: usize, z: usize, level: f32) -> bool {
    let (size_x, size_z) = data.size();
    let heights = data.heights();
    [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|&(dx, dz)| {
        let (cx, cz) = ((x + dx).min(size_x - 1), (z + dz).min(size_z - 1));
        heights[cz * size_x + cx] < level
    })
}

fn apply_one(
    data: &mut TerrainData,
    placement: &Placement,
    brush: &Brush,
    operation: &Operation,
    center: Vec3,
    flipped: bool,
) -> SampleRect {
    let center_xz = Vec2::new(center.x, center.z);
    let rect = footprint(data, placement, center_xz, brush.radius);
    if rect.is_empty() {
        return rect;
    }
    let (size_x, _) = data.size();
    let cell = placement.cell_size(data);
    // Every weight first, from the heights as they were, so changing one
    // sample doesn't affect its neighbours' slopes or smoothing.
    let mut weights = Vec::with_capacity(rect.width() * rect.depth());
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let mut weight = brush.weight(at - center_xz);
            if weight > 0.0 {
                weight *= limits_mask(data, placement, brush, x, z);
            }
            weights.push(weight);
        }
    }
    if weights.iter().all(|&weight| weight <= 0.0) {
        return SampleRect::default();
    }

    if let Operation::Scatter(scatter) = operation {
        scatter::apply_scatter(data, placement, brush, rect, &weights, scatter, center_xz);
        return rect;
    }

    if let Operation::Holes { fill } = operation {
        // Every cell whose corner the brush reaches, whatever its strength.
        let holes = data.holes_mut_in(rect);
        let mut index = 0;
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                if weights[index] > 0.0 {
                    holes[z * size_x + x] = !fill;
                }
                index += 1;
            }
        }
        return rect;
    }

    if let Operation::Water { level, erase, dig } = operation {
        let target = if *erase {
            axcenity_core::NO_WATER
        } else {
            placement.height_of(*level).clamp(0.0, 1.0)
        };
        let dug =
            (!*erase && *dig > 0.0).then(|| dig_pond(data, placement, brush, center, *level, *dig));
        let filled =
            (*erase && *dig > 0.0).then(|| fill_pond(data, placement, brush, center, *level));
        let pond = placement.height_of(*level).clamp(0.0, 1.0);
        // Each cell's new level first, from the levels as they are; only
        // the cells that change are written, so a stamp that changes
        // nothing (the brush held still over water it has filled) marks no
        // chunk as changed, and nothing is built again for it.
        let current = data.water();
        let mut changes = Vec::new();
        let mut index = 0;
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                let weight = weights[index];
                index += 1;
                let cell = current
                    .get(z * size_x + x)
                    .copied()
                    .unwrap_or(axcenity_core::NO_WATER);
                // A dug pond fills the cells its water stands in, where a
                // corner's ground is under it (a cell whose own corner the
                // brush missed too), and no others.
                let weight = if dug.is_some() {
                    if !dips_under(data, x, z, target) {
                        continue;
                    }
                    weight.max(f32::MIN_POSITIVE)
                } else if filled.is_some() {
                    // Filled in: the cells whose ground is all over the
                    // water now lose it, and the brush takes it from those
                    // with every corner well inside it, as ever (a hollow
                    // shaped by hand isn't filled, but its water goes).
                    let well_inside = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|&(dx, dz)| {
                        let (cx, cz) = (x + dx, z + dz);
                        cx < rect.x1
                            && cz < rect.z1
                            && weights[(cz - rect.z0) * rect.width() + cx - rect.x0] >= 0.25
                    });
                    if !well_inside && dips_under(data, x, z, pond) {
                        continue;
                    }
                    1.0
                } else {
                    weight
                };
                if weight <= 0.0 {
                    continue;
                }
                let level = if *erase {
                    // Only erase where the brush has meaningful coverage so
                    // feathered brush borders don't chop out distant cells.
                    if weight >= 0.25 {
                        axcenity_core::NO_WATER
                    } else {
                        cell
                    }
                } else if cell >= 0.0 && weight < 1.0 {
                    // Smoothly blend water levels at brush falloff borders when
                    // painting over existing water, avoiding harsh vertical steps.
                    let blend = (weight * brush.strength).clamp(0.0, 1.0);
                    cell + (target - cell) * blend
                } else {
                    target
                };
                if level.to_bits() != cell.to_bits() {
                    changes.push((x, z, level));
                }
            }
        }
        let dug = dug.or(filled).unwrap_or_default();
        let Some(changed) = changes
            .iter()
            .fold(None, |bounds: Option<SampleRect>, &(x, z, _)| {
                let one = SampleRect::new(x, z, x + 1, z + 1);
                Some(bounds.map_or(one, |bounds| bounds.union(one)))
            })
        else {
            return dug;
        };
        let water = data.water_mut_in(changed);
        for (x, z, level) in changes {
            water[z * size_x + x] = level;
        }
        return changed.union(dug);
    }

    // How much of the grass each changed sample is to have thinned, toward
    // which it moves.
    let thin_to = match *operation {
        Operation::Grass { erase: false, .. } => Some(0),
        Operation::Grass {
            erase: true,
            all: true,
            ..
        } => Some(255),
        Operation::Thin { leave } => Some((255.0 * (1.0 - leave.clamp(0.0, 1.0))).round() as u8),
        _ => None,
    };
    let thinned = match thin_to {
        // Nothing to bring back on a terrain nothing ever thinned.
        Some(0) if !data.has_thinned() => SampleRect::default(),
        Some(target) => thin_grass(data, rect, &weights, target, brush.strength),
        None => SampleRect::default(),
    };
    if let Operation::Thin { .. } = operation {
        return thinned;
    }

    if let Operation::Grass { slot, erase, all } = *operation {
        // Only the samples that change are written, so a stamp that
        // changes nothing (the brush held still over full grass) marks no
        // chunk as changed.
        let current = data.grass();
        let mut changes = Vec::new();
        let mut index = 0;
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                let weight = weights[index];
                index += 1;
                if weight <= 0.0 {
                    continue;
                }
                let before = current
                    .get(z * size_x + x)
                    .copied()
                    .unwrap_or([0; MAX_GRASS_TYPES]);
                let after = grass_sample(before, slot, erase, all, weight * brush.strength);
                if after != before {
                    changes.push((x, z, after));
                }
            }
        }
        let Some(changed) = changes
            .iter()
            .fold(None, |bounds: Option<SampleRect>, &(x, z, _)| {
                let one = SampleRect::new(x, z, x + 1, z + 1);
                Some(bounds.map_or(one, |bounds| bounds.union(one)))
            })
        else {
            return thinned;
        };
        let grass = data.grass_mut_in(changed);
        for (x, z, after) in changes {
            grass[z * size_x + x] = after;
        }
        return if thinned.is_empty() {
            changed
        } else {
            changed.union(thinned)
        };
    }

    if !operation.sculpts() {
        let paint = data.paint_mut_in(rect);
        let mut index = 0;
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                let weight = weights[index];
                index += 1;
                if weight > 0.0 {
                    let sample = &mut paint[z * size_x + x];
                    *sample = paint_sample(*sample, operation, weight * brush.strength);
                }
            }
        }
        return rect;
    }

    let to_height = 1.0 / placement.size.y;
    let raise = brush.strength * raise_per_stamp(brush.radius) * to_height;
    let blend = (brush.strength * BLEND_PER_STAMP).clamp(0.0, 1.0);
    let limits = brush
        .height_limits
        .map(|(low, high)| (low * to_height, high * to_height));
    // Smoothing reads the heights as they were, one sample around.
    let before = data.read_region(rect.grown(2, data.size().0, data.size().1));
    let old = |x: usize, z: usize| {
        let x = x.clamp(before.rect.x0, before.rect.x1 - 1);
        let z = z.clamp(before.rect.z0, before.rect.z1 - 1);
        before.heights[(z - before.rect.z0) * before.rect.width() + (x - before.rect.x0)]
    };
    let noise_of = |seed: u64| Noise::new(seed);
    let heights = data.heights_mut_in(rect);
    let mut index = 0;
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let weight = weights[index];
            index += 1;
            if weight <= 0.0 {
                continue;
            }
            let height = old(x, z);
            let world = placement.world_xz_at(cell, x, z);
            let local = (world - center_xz) / brush.radius.max(0.01);
            let new = match operation {
                Operation::Raise => height + raise * weight,
                Operation::Lower => height - raise * weight,
                Operation::Smooth => {
                    // A 3 × 3 blur: removes bumps a few samples across, and
                    // only slowly wears down bigger shapes.
                    let mut sum = 0.0;
                    let mut total = 0.0;
                    for dz in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let k = if dx == 0 && dz == 0 {
                                4.0
                            } else if dx == 0 || dz == 0 {
                                2.0
                            } else {
                                1.0
                            };
                            let nx = (x as i32 + dx).max(0) as usize;
                            let nz = (z as i32 + dz).max(0) as usize;
                            sum += old(nx, nz) * k;
                            total += k;
                        }
                    }
                    height + (sum / total - height) * blend * weight
                }
                Operation::Flatten { target, mode } => {
                    let target = placement.height_of(*target);
                    let moved = height + (target - height) * blend * weight;
                    match mode {
                        FlattenMode::Both => moved,
                        FlattenMode::RaiseOnly => moved.max(height),
                        FlattenMode::LowerOnly => moved.min(height),
                    }
                }
                Operation::Sculpt { mode, step } => {
                    let distance = local.length().min(1.0);
                    match mode {
                        SculptMode::Hill => height + raise * weight * weight,
                        SculptMode::Basin => height - raise * weight * weight,
                        SculptMode::Ridge => {
                            height + raise * (1.0 - distance).powi(2) * 2.0 * weight
                        }
                        SculptMode::Valley => {
                            height - raise * (1.0 - distance).powi(2) * 2.0 * weight
                        }
                        SculptMode::Terrace => {
                            let step = (step.max(0.1)) * to_height;
                            let level = (height / step).round() * step;
                            height + (level - height) * blend * weight
                        }
                    }
                }
                Operation::Noise {
                    amplitude,
                    scale,
                    seed,
                } => {
                    let noise = noise_of(*seed).fbm(
                        world.x / scale.max(0.1),
                        world.y / scale.max(0.1),
                        4,
                        0.5,
                        2.0,
                    );
                    height + noise * amplitude * to_height * brush.strength * weight * 0.25
                }
                Operation::Stamp(stamp) => {
                    let turn = if flipped {
                        -stamp.rotation
                    } else {
                        stamp.rotation
                    }
                    .to_radians();
                    let (sin, cos) = turn.sin_cos();
                    let (u, v) = (
                        local.x * cos + local.y * sin,
                        -local.x * sin + local.y * cos,
                    );
                    let shape = match &stamp.image {
                        Some(image) => image.sample(u, v),
                        None => stamp.shape.height(u, v),
                    };
                    let lift = shape * stamp.height * to_height * brush.strength.max(0.05) * 2.0;
                    match stamp.mode {
                        StampMode::Add => height + lift * weight,
                        StampMode::Max => {
                            let level = placement.height_of(center.y) + lift;
                            height + (level.max(height) - height) * weight
                        }
                        StampMode::Min => {
                            let level = placement.height_of(center.y) + lift;
                            height + (level.min(height) - height) * weight
                        }
                    }
                }
                Operation::Paint { .. }
                | Operation::Erase { .. }
                | Operation::Scatter(_)
                | Operation::Holes { .. }
                | Operation::Water { .. }
                | Operation::Grass { .. }
                | Operation::Thin { .. } => height,
            };
            let new = match limits {
                // Raising stops at the top limit and lowering at the bottom;
                // ground already past one isn't pulled back.
                Some((_, high)) if new > height => new.min(high.max(height)),
                Some((low, _)) if new < height => new.max(low.min(height)),
                _ => new,
            };
            heights[z * size_x + x] = new;
        }
    }
    data.clamp_heights_in(rect);
    rect
}

impl Placement {
    /// The world X and Z of sample (`x`, `z`), with the cell size already known.
    fn world_xz_at(&self, cell: Vec2, x: usize, z: usize) -> Vec2 {
        Vec2::new(
            self.position.x - self.size.x / 2.0 + x as f32 * cell.x,
            self.position.z - self.size.z / 2.0 + z as f32 * cell.y,
        )
    }
}

/// 1 where the brush's height and slope limits let it act on sample
/// (`x`, `z`), 0 where not.
fn limits_mask(
    data: &TerrainData,
    placement: &Placement,
    brush: &Brush,
    x: usize,
    z: usize,
) -> f32 {
    if let Some((low, high)) = brush.height_limits {
        let units = data.height(x as isize, z as isize) * placement.size.y;
        if units < low || units > high {
            return 0.0;
        }
    }
    if let Some((low, high)) = brush.slope_limits {
        let slope = placement.slope_degrees(data, x, z);
        if slope < low || slope > high {
            return 0.0;
        }
    }
    1.0
}

/// Moves how much of the grass is thinned at each sample under the brush
/// (`weights`, row by row over `rect`) toward `target` (0 to 255), by the
/// brush's weight there times `strength`, and returns the samples changed.
fn thin_grass(
    data: &mut TerrainData,
    rect: SampleRect,
    weights: &[f32],
    target: u8,
    strength: f32,
) -> SampleRect {
    let (size_x, _) = data.size();
    let mut changes = Vec::new();
    let mut index = 0;
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let weight = weights[index];
            index += 1;
            if weight <= 0.0 {
                continue;
            }
            let before = data.thinned().get(z * size_x + x).copied().unwrap_or(0);
            let after = step_toward(before, target, weight * strength);
            if after != before {
                changes.push((x, z, after));
            }
        }
    }
    let Some(changed) = changes
        .iter()
        .fold(None, |bounds: Option<SampleRect>, &(x, z, _)| {
            let one = SampleRect::new(x, z, x + 1, z + 1);
            Some(bounds.map_or(one, |bounds| bounds.union(one)))
        })
    else {
        return SampleRect::default();
    };
    let thinned = data.thinned_mut_in(changed);
    for (x, z, after) in changes {
        thinned[z * size_x + x] = after;
    }
    changed
}

/// `from` moved toward `to` by `amount` (0 to 1) of the way, and at least
/// one step, so a light brush still gets there.
fn step_toward(from: u8, to: u8, amount: f32) -> u8 {
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 || from == to {
        return from;
    }
    let (start, end) = (f32::from(from), f32::from(to));
    let moved = start + (end - start) * amount;
    let moved = if end > start {
        moved.ceil().max(start + 1.0).min(end)
    } else {
        moved.floor().min(start - 1.0).max(end)
    };
    moved as u8
}

/// One sample's painted grass after painting type `slot` with `amount` (0
/// to 1), or erasing it (or every type, with `all`). Painting moves `slot`
/// toward the whole ground and takes the rest from the other types, so
/// another type painted over grass replaces it; at least one step of 255 is
/// taken, so a light brush still gets there.
pub fn grass_sample(
    sample: GrassWeights,
    slot: usize,
    erase: bool,
    all: bool,
    amount: f32,
) -> GrassWeights {
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 || slot >= MAX_GRASS_TYPES {
        return sample;
    }
    let step = |weight: u8, toward: u8| -> u8 {
        let (from, to) = (f32::from(weight), f32::from(toward));
        let moved = from + (to - from) * amount;
        let moved = if to > from {
            moved.ceil().max(from + 1.0).min(to)
        } else {
            moved.floor().min(from - 1.0).max(to)
        };
        moved as u8
    };
    let mut out = sample;
    if erase {
        for (i, weight) in out.iter_mut().enumerate() {
            if (all || i == slot) && *weight > 0 {
                *weight = step(*weight, 0);
            }
        }
        return out;
    }
    if out[slot] < 255 {
        out[slot] = step(out[slot], 255);
    }
    // The others share what's left, each keeping its part of it.
    let room = 255 - u32::from(out[slot]);
    let others: u32 = (0..MAX_GRASS_TYPES)
        .filter(|&i| i != slot)
        .map(|i| u32::from(out[i]))
        .sum();
    if others > room {
        for (i, weight) in out.iter_mut().enumerate() {
            if i != slot {
                *weight = (u32::from(*weight) * room / others) as u8;
            }
        }
    }
    out
}

/// One sample's paint after painting or erasing with `amount` (0 to 1).
/// Paint adds up to at most 255; painting takes from the unlocked layers
/// and from what's left to the automatic rules.
pub fn paint_sample(sample: PaintWeights, operation: &Operation, amount: f32) -> PaintWeights {
    let amount = amount.clamp(0.0, 1.0);
    let mut weights = sample.map(|w| w as f32 / 255.0);
    match operation {
        Operation::Paint {
            layer,
            mode,
            locked,
        } => {
            let layer = (*layer).min(MAX_TERRAIN_LAYERS - 1);
            let amount = match mode {
                PaintMode::Blend => amount,
                PaintMode::Replace => {
                    if amount > 0.0 {
                        1.0
                    } else {
                        0.0
                    }
                }
            };
            for (index, weight) in weights.iter_mut().enumerate() {
                if index != layer && !locked[index] {
                    *weight *= 1.0 - amount;
                }
            }
            let others: f32 = (0..MAX_TERRAIN_LAYERS)
                .filter(|&index| index != layer)
                .map(|index| weights[index])
                .sum();
            let room = (1.0 - others).max(0.0);
            weights[layer] = (weights[layer] * (1.0 - amount) + amount).min(room);
        }
        Operation::Erase { locked } => {
            for (index, weight) in weights.iter_mut().enumerate() {
                if !locked[index] {
                    *weight *= 1.0 - amount;
                }
            }
        }
        _ => return sample,
    }
    quantize(weights)
}

/// Weights from 0 to 1 as bytes adding up to at most 255.
fn quantize(weights: [f32; MAX_TERRAIN_LAYERS]) -> PaintWeights {
    let mut bytes = weights.map(|w| (w.clamp(0.0, 1.0) * 255.0).round() as u8);
    loop {
        let total: u32 = bytes.iter().map(|&b| u32::from(b)).sum();
        if total <= 255 {
            return bytes;
        }
        // Rounding up went over: take one from the biggest.
        if let Some(biggest) = bytes.iter_mut().max() {
            *biggest -= 1;
        }
    }
}

/// Spaces a stroke's stamps evenly along the mouse's path.
#[derive(Clone, Debug, Default)]
pub struct Stroke {
    last: Option<Vec3>,
    /// Units moved since the last stamp.
    travelled: f32,
    /// Seconds since the last stamp.
    waited: f32,
}

impl Stroke {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the stroke to `to` after `seconds`, and returns where to
    /// stamp: the first point, then one every `spacing` units along the
    /// way, or, held still, one every `repeat` seconds (if given).
    pub fn advance(
        &mut self,
        to: Vec3,
        spacing: f32,
        seconds: f32,
        repeat: Option<f32>,
    ) -> Vec<Vec3> {
        let spacing = spacing.max(0.01);
        let Some(last) = self.last else {
            self.last = Some(to);
            self.waited = 0.0;
            return vec![to];
        };
        let mut stamps = Vec::new();
        let step = to - last;
        let length = Vec2::new(step.x, step.z).length();
        if length > 0.0 {
            // The distance from `last` to the next stamp.
            let mut along = spacing - self.travelled;
            while along <= length && stamps.len() < MAX_STAMPS_PER_STEP {
                stamps.push(last + step * (along / length));
                along += spacing;
            }
            self.travelled = (self.travelled + length) % spacing;
            if stamps.len() == MAX_STAMPS_PER_STEP {
                self.travelled = 0.0;
            }
        }
        self.last = Some(to);
        if stamps.is_empty() {
            self.waited += seconds;
            if let Some(repeat) = repeat
                && self.waited >= repeat
            {
                // It counts as a stamp along the way too, so a slow drag
                // stamps as often as holding still, not that and more.
                self.waited = 0.0;
                self.travelled = 0.0;
                stamps.push(to);
            }
        } else {
            self.waited = 0.0;
        }
        stamps
    }
}

/// The samples one chunk keeps for undo: its cells, without the edge it
/// shares with the next chunk, so no two chunks keep the same sample.
fn kept_rect(data: &TerrainData, cx: usize, cz: usize) -> SampleRect {
    let (size_x, size_z) = data.size();
    let (chunks_x, chunks_z) = data.chunk_counts();
    let end = |c: usize, chunks: usize, size: usize| {
        if c + 1 == chunks {
            size
        } else {
            (c + 1) * CHUNK_CELLS
        }
    };
    SampleRect::new(
        cx * CHUNK_CELLS,
        cz * CHUNK_CELLS,
        end(cx, chunks_x, size_x),
        end(cz, chunks_z, size_z),
    )
}

/// Collects what a stroke changes, chunk by chunk, for one undo step.
#[derive(Debug, Default)]
pub struct EditRecorder {
    /// Each changed chunk as it was before the stroke first changed it.
    before: BTreeMap<(usize, usize), TerrainRegion>,
}

impl EditRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call before changing the samples in `rect`: keeps a copy of each
    /// chunk there that isn't kept yet.
    pub fn before_change(&mut self, data: &TerrainData, rect: SampleRect) {
        if rect.is_empty() {
            return;
        }
        let (chunks_x, chunks_z) = data.chunk_counts();
        let first = |sample: usize, chunks: usize| (sample / CHUNK_CELLS).min(chunks - 1);
        for cz in first(rect.z0, chunks_z)..=first(rect.z1 - 1, chunks_z) {
            for cx in first(rect.x0, chunks_x)..=first(rect.x1 - 1, chunks_x) {
                self.before
                    .entry((cx, cz))
                    .or_insert_with(|| data.read_region(kept_rect(data, cx, cz)));
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.before.is_empty()
    }

    /// The samples of the chunks kept so far.
    pub fn kept(&self) -> impl Iterator<Item = SampleRect> + '_ {
        self.before.values().map(|region| region.rect)
    }

    /// Cell (`x`, `z`)'s painted water level before the step, if its chunk
    /// is kept: `Some(None)` for none, `None` if the step hasn't kept it
    /// (so it hasn't changed).
    pub fn water_before(&self, x: usize, z: usize) -> Option<Option<f32>> {
        let region = self.before.values().find(|region| {
            let r = region.rect;
            (r.x0..r.x1).contains(&x) && (r.z0..r.z1).contains(&z)
        })?;
        if region.water.is_empty() {
            return Some(None);
        }
        let r = region.rect;
        let level = region.water[(z - r.z0) * r.width() + (x - r.x0)];
        Some((level != axcenity_core::NO_WATER).then_some(level))
    }

    /// The finished stroke: each kept chunk before and as it is now.
    /// `None` if nothing actually changed.
    pub fn finish(self, data: &TerrainData) -> Option<TerrainEdit> {
        let mut edit = TerrainEdit::default();
        for region in self.before.into_values() {
            let now = data.read_region(region.rect);
            if now != region {
                edit.before.push(region);
                edit.after.push(now);
            }
        }
        (!edit.before.is_empty()).then_some(edit)
    }
}

/// A stroke's changes: the chunks it changed, before and after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerrainEdit {
    pub before: Vec<TerrainRegion>,
    pub after: Vec<TerrainRegion>,
}

impl TerrainEdit {
    pub fn undo(&self, data: &mut TerrainData) {
        for region in &self.before {
            data.write_region(region);
        }
    }

    pub fn redo(&self, data: &mut TerrainData) {
        for region in &self.after {
            data.write_region(region);
        }
    }

    /// Every sample it changes.
    pub fn rect(&self) -> SampleRect {
        self.before
            .iter()
            .fold(SampleRect::default(), |rect, region| {
                rect.union(region.rect)
            })
    }
}

#[cfg(test)]
mod tests;
