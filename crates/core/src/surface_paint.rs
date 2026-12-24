//! Painted layers on surfaces: what a `SurfacePaint` holds.
//!
//! A `SurfacePaint` inside a part paints its `PaintLayer`s (brick, moss,
//! plaster, dirt) over the part's own look, as a terrain's layers are
//! painted over its ground. Where each layer shows is a [`PaintMask`]: a
//! grid of texels over the part's surface, `Detail` texels a unit, kept in
//! the SurfacePaint's `Data` text. It's not stored on the corners of the
//! mesh, so a plain wall with four corners gets as fine a paint as a
//! sculpted rock.
//!
//! The grid lies on the six sides of a box round what's painted, in the
//! part's own frame (its middle, turned with it), so a part that moves or
//! turns takes its paint along, and one made bigger keeps the paint where
//! it was, in units from its middle, rather than stretching it. Each side
//! is seen straight on (a [`Face`]): a surface facing mostly +X is painted
//! on the +X side's grid at its Z and Y, and so on.
//!
//! A model's surfaces aren't all on its box: two that face the same way
//! at different depths (a statue's nose and cheek) would share one texel.
//! So a model's mask is sliced ([`MODEL_SLICE`] deep along each side's
//! axis): each slice has its own grid, a dab paints the slices its ball
//! reaches and a surface reads the slice it lies in.
//!
//! Each texel holds a weight from 0 to 255 for each painted layer; what's
//! left over to 255 is the part's own look. Only 16×16 tiles that hold
//! paint are kept, so an unpainted part costs nothing and a dab on a big
//! floor only keeps what it touched.

use std::collections::BTreeMap;

/// The most painted layers a SurfacePaint blends over the part's own look.
pub const MAX_PAINT_LAYERS: usize = 7;

/// Texels along a tile's side.
pub const TILE: i32 = 16;

const TEXELS_PER_TILE: usize = (TILE * TILE) as usize;

/// The default `Detail`: texels a unit, so a texel is about 6 cm.
pub const DEFAULT_DETAIL: f32 = 16.0;

/// The finest and coarsest `Detail` a mask is kept at.
pub const DETAIL_RANGE: (f32, f32) = (2.0, 64.0);

/// How deep a model's paint slices are, in units (see the module docs).
pub const MODEL_SLICE: f32 = 0.5;

/// A texel's weights, one per painted layer.
pub type Weights = [u8; MAX_PAINT_LAYERS];

/// One side of the box a mask lies on, by the way it faces in the
/// painted part's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::PosX,
        Face::NegX,
        Face::PosY,
        Face::NegY,
        Face::PosZ,
        Face::NegZ,
    ];

    /// The way it faces, one unit long.
    pub fn direction(self) -> [f32; 3] {
        match self {
            Face::PosX => [1.0, 0.0, 0.0],
            Face::NegX => [-1.0, 0.0, 0.0],
            Face::PosY => [0.0, 1.0, 0.0],
            Face::NegY => [0.0, -1.0, 0.0],
            Face::PosZ => [0.0, 0.0, 1.0],
            Face::NegZ => [0.0, 0.0, -1.0],
        }
    }

    /// The side a surface facing `normal` is painted on: the axis it
    /// faces most along.
    pub fn facing(normal: [f32; 3]) -> Face {
        let [x, y, z] = normal.map(f32::abs);
        if x >= y && x >= z {
            if normal[0] >= 0.0 {
                Face::PosX
            } else {
                Face::NegX
            }
        } else if y >= z {
            if normal[1] >= 0.0 {
                Face::PosY
            } else {
                Face::NegY
            }
        } else if normal[2] >= 0.0 {
            Face::PosZ
        } else {
            Face::NegZ
        }
    }

    /// Where `point` (in the part's frame) is on this side's grid, in
    /// units: X sides by Z and Y, Y sides by X and Z, Z sides by X and Y.
    pub fn coords(self, point: [f32; 3]) -> [f32; 2] {
        match self {
            Face::PosX | Face::NegX => [point[2], point[1]],
            Face::PosY | Face::NegY => [point[0], point[2]],
            Face::PosZ | Face::NegZ => [point[0], point[1]],
        }
    }

    /// The axis it faces along: 0 X, 1 Y, 2 Z.
    pub fn axis(self) -> usize {
        match self {
            Face::PosX | Face::NegX => 0,
            Face::PosY | Face::NegY => 1,
            Face::PosZ | Face::NegZ => 2,
        }
    }

    /// The point on this side's plane at `depth` along its axis with grid
    /// coordinates `coords`: the inverse of [`coords`](Self::coords).
    pub fn point(self, coords: [f32; 2], depth: f32) -> [f32; 3] {
        let [a, b] = coords;
        match self.axis() {
            0 => [depth, b, a],
            1 => [a, depth, b],
            _ => [a, b, depth],
        }
    }

    fn index(self) -> u8 {
        self as u8
    }

    fn from_index(index: u8) -> Option<Face> {
        Face::ALL.get(index as usize).copied()
    }
}

/// Which 16×16 tile of a side, by its place on the side's grid, and the
/// slice it's in (0 on a mask that isn't sliced).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    pub face: Face,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// Where each painted layer shows on a SurfacePaint's part. See the
/// module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintMask {
    detail: f32,
    /// How deep its slices are (a model's, [`MODEL_SLICE`]); 0: one grid a
    /// side.
    slice: f32,
    tiles: BTreeMap<TileKey, Box<[Weights; TEXELS_PER_TILE]>>,
}

impl Default for PaintMask {
    fn default() -> Self {
        Self::new(DEFAULT_DETAIL)
    }
}

/// One brush dab, in the painted part's frame.
#[derive(Clone, Copy, Debug)]
pub struct Dab {
    /// Where it lands on the surface.
    pub center: [f32; 3],
    /// Which way the surface faces there, one unit long.
    pub normal: [f32; 3],
    /// In units.
    pub radius: f32,
    /// 0 to 1: how far toward the layer one dab goes at its middle.
    pub strength: f32,
    /// 0 to 1: the share of the radius painted at full strength before it
    /// fades out to the edge.
    pub hardness: f32,
    /// The layer painted: 0 is the part's own look (painting it takes the
    /// other layers off), 1 to [`MAX_PAINT_LAYERS`] the SurfacePaint's.
    pub layer: usize,
    /// Takes `layer` off instead of painting it.
    pub erase: bool,
}

/// The box round what's painted, in its frame: the planes its sides'
/// grids lie in, so a dab near an edge goes round it onto the next side
/// as far as its radius reaches. A model (whose surfaces aren't only on
/// its box) is painted without one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    /// The depth of `face`'s plane along its axis.
    pub fn depth(&self, face: Face) -> f32 {
        let axis = face.axis();
        match face {
            Face::PosX | Face::PosY | Face::PosZ => self.max[axis],
            _ => self.min[axis],
        }
    }

    /// `face`'s extent on its grid, in units: its lowest and highest
    /// coordinates.
    pub fn rect(&self, face: Face) -> ([f32; 2], [f32; 2]) {
        (face.coords(self.min), face.coords(self.max))
    }
}

impl PaintMask {
    /// An empty mask with `detail` texels a unit (clamped to
    /// [`DETAIL_RANGE`]).
    pub fn new(detail: f32) -> Self {
        Self {
            detail: clamp_detail(detail),
            slice: 0.0,
            tiles: BTreeMap::new(),
        }
    }

    /// Slices it in depth, as a model's mask is, if nothing's painted yet
    /// (a mask painted before keeps its one grid a side).
    pub fn slice_for_model(&mut self) {
        if self.tiles.is_empty() {
            self.slice = MODEL_SLICE;
        }
    }

    /// Whether it's sliced in depth (a model's).
    pub fn is_sliced(&self) -> bool {
        self.slice > 0.0
    }

    /// The slice of `face`'s grid that `point` (in the frame) is in: 0
    /// unless it's sliced.
    pub fn slice_of(&self, face: Face, point: [f32; 3]) -> i32 {
        if self.slice > 0.0 {
            (point[face.axis()] / self.slice).floor() as i32
        } else {
            0
        }
    }

    /// Texels a unit.
    pub fn detail(&self) -> f32 {
        self.detail
    }

    /// Whether nothing is painted.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// The tiles that hold paint, in order.
    pub fn tiles(&self) -> impl Iterator<Item = (&TileKey, &[Weights; TEXELS_PER_TILE])> {
        self.tiles.iter().map(|(key, texels)| (key, &**texels))
    }

    /// Which layers have any paint, as bits (bit 0 is layer 1).
    pub fn used_layers(&self) -> u8 {
        let mut used = 0u8;
        for texels in self.tiles.values() {
            for texel in texels.iter() {
                for (layer, &weight) in texel.iter().enumerate() {
                    if weight > 0 {
                        used |= 1 << layer;
                    }
                }
            }
        }
        used
    }

    /// The weights of texel (`x`, `y`) of `face`'s grid (texel `x` covers
    /// `x / detail` to `(x + 1) / detail` units).
    pub fn texel(&self, face: Face, x: i32, y: i32) -> Weights {
        self.texel_in(face, x, y, 0)
    }

    /// As [`texel`](Self::texel), in slice `z` (see
    /// [`slice_of`](Self::slice_of)).
    pub fn texel_in(&self, face: Face, x: i32, y: i32, z: i32) -> Weights {
        let key = TileKey {
            face,
            x: x.div_euclid(TILE),
            y: y.div_euclid(TILE),
            z,
        };
        self.tiles
            .get(&key)
            .map_or([0; MAX_PAINT_LAYERS], |texels| {
                texels[texel_index(x.rem_euclid(TILE), y.rem_euclid(TILE))]
            })
    }

    /// Each layer's share (0 to 1) where `point` is, on a surface facing
    /// `normal`, both in the part's frame: index 0 is the part's own look,
    /// then the painted layers. They add up to 1.
    pub fn shares_at(&self, point: [f32; 3], normal: [f32; 3]) -> [f32; MAX_PAINT_LAYERS + 1] {
        let face = Face::facing(normal);
        let [u, v] = face.coords(point);
        let texel = self.texel_in(
            face,
            (u * self.detail).floor() as i32,
            (v * self.detail).floor() as i32,
            self.slice_of(face, point),
        );
        let mut shares = [0.0; MAX_PAINT_LAYERS + 1];
        let mut painted = 0.0;
        for (layer, &weight) in texel.iter().enumerate() {
            shares[layer + 1] = weight as f32 / 255.0;
            painted += shares[layer + 1];
        }
        shares[0] = (1.0 - painted).max(0.0);
        shares
    }

    /// Paints one dab. With `bounds` (a part's box), texels within the
    /// radius in 3D are painted on every side the dab faces and the sides
    /// next to it, so paint goes round an edge; without, only the sides the
    /// surface faces are, by distance across them. Returns whether anything
    /// changed.
    pub fn dab(&mut self, dab: &Dab, bounds: Option<&Bounds>) -> bool {
        if !dab.radius.is_finite()
            || dab.radius <= 0.0
            || dab.layer > MAX_PAINT_LAYERS
            || dab.strength.is_nan()
            || dab.strength <= 0.0
        {
            return false;
        }
        let strength = dab.strength.min(1.0);
        let hardness = dab.hardness.clamp(0.0, 1.0);
        // A model's first paint slices it (one painted before slices keeps
        // its single grid).
        if bounds.is_none() {
            self.slice_for_model();
        }
        let mut changed = false;
        for face in Face::ALL {
            let facing = dot(dab.normal, face.direction());
            // A side the surface faces away from (the other face of a
            // wall) is never painted.
            let reach = match bounds {
                Some(_) => facing > -0.1,
                None => facing > 0.3,
            };
            if !reach {
                continue;
            }
            // Without a box, a surface at an angle to the side paints it
            // less, so two sides blend across a curve.
            let face_strength = match bounds {
                Some(_) => 1.0,
                None => smoothstep(0.3, 0.6, facing),
            };
            let [cu, cv] = face.coords(dab.center);
            let depth = bounds.map(|b| b.depth(face));
            let to_plane = depth.map_or(0.0, |d| d - dab.center[face.axis()]);
            if to_plane.abs() > dab.radius {
                continue;
            }
            // The disc on this side's plane the ball of the dab cuts.
            let across = (dab.radius * dab.radius - to_plane * to_plane).sqrt();
            let rect = bounds.map(|b| b.rect(face));
            let lo = |c: f32, r: usize| {
                let mut low = c - across;
                if let Some((min, _)) = rect {
                    low = low.max(min[r]);
                }
                (low * self.detail).floor() as i32
            };
            let hi = |c: f32, r: usize| {
                let mut high = c + across;
                if let Some((_, max)) = rect {
                    high = high.min(max[r]);
                }
                (high * self.detail).ceil() as i32
            };
            let (x0, x1, y0, y1) = (lo(cu, 0), hi(cu, 0), lo(cv, 1), hi(cv, 1));
            if x1 < x0 || y1 < y0 {
                continue;
            }
            // The slices the ball reaches.
            let depth_of = |offset: f32| {
                let mut point = dab.center;
                point[face.axis()] += offset;
                self.slice_of(face, point)
            };
            let (z0, z1) = (depth_of(-dab.radius), depth_of(dab.radius));
            for z in z0..=z1 {
                for y in y0..y1 {
                    for x in x0..x1 {
                        let u = (x as f32 + 0.5) / self.detail;
                        let v = (y as f32 + 0.5) / self.detail;
                        let distance = match depth {
                            Some(depth) => {
                                let at = face.point([u, v], depth);
                                length(sub(at, dab.center))
                            }
                            None => ((u - cu).powi(2) + (v - cv).powi(2)).sqrt(),
                        };
                        if distance >= dab.radius {
                            continue;
                        }
                        let t = distance / dab.radius;
                        let falloff = if t <= hardness {
                            1.0
                        } else {
                            1.0 - smoothstep(hardness, 1.0, t)
                        };
                        let amount = strength * falloff * face_strength;
                        if amount <= 0.0 {
                            continue;
                        }
                        changed |= self.change_texel(face, x, y, z, |texel| {
                            apply(texel, dab.layer, amount, dab.erase)
                        });
                    }
                }
            }
        }
        changed
    }

    /// Paints `layer` over the whole of `face` between `min` and `max`
    /// (units on its grid) by `amount` (0 to 1; 1 covers it), or takes it
    /// off with `erase`. Returns whether anything changed.
    pub fn fill(
        &mut self,
        face: Face,
        min: [f32; 2],
        max: [f32; 2],
        layer: usize,
        amount: f32,
        erase: bool,
    ) -> bool {
        if layer > MAX_PAINT_LAYERS || amount.is_nan() || amount <= 0.0 {
            return false;
        }
        let x0 = (min[0] * self.detail).floor() as i32;
        let x1 = (max[0] * self.detail).ceil() as i32;
        let y0 = (min[1] * self.detail).floor() as i32;
        let y1 = (max[1] * self.detail).ceil() as i32;
        let mut changed = false;
        for y in y0..y1 {
            for x in x0..x1 {
                changed |= self.change_texel(face, x, y, 0, |texel| {
                    apply(texel, layer, amount.min(1.0), erase)
                });
            }
        }
        changed
    }

    /// Paints `layer` over every side of `bounds` (every slice of a sliced
    /// mask's, through the box's depth) by `amount`, or takes it off with
    /// `erase`. Returns whether anything changed.
    pub fn fill_all(&mut self, bounds: &Bounds, layer: usize, amount: f32, erase: bool) -> bool {
        if !self.is_sliced() {
            let mut changed = false;
            for face in Face::ALL {
                let (min, max) = bounds.rect(face);
                changed |= self.fill(face, min, max, layer, amount, erase);
            }
            return changed;
        }
        if layer > MAX_PAINT_LAYERS || amount.is_nan() || amount <= 0.0 {
            return false;
        }
        let mut changed = false;
        for face in Face::ALL {
            let (min, max) = bounds.rect(face);
            let (z0, z1) = (
                self.slice_of(face, bounds.min),
                self.slice_of(face, bounds.max),
            );
            let x0 = (min[0] * self.detail).floor() as i32;
            let x1 = (max[0] * self.detail).ceil() as i32;
            let y0 = (min[1] * self.detail).floor() as i32;
            let y1 = (max[1] * self.detail).ceil() as i32;
            for z in z0..=z1 {
                for y in y0..y1 {
                    for x in x0..x1 {
                        changed |= self.change_texel(face, x, y, z, |texel| {
                            apply(texel, layer, amount.min(1.0), erase)
                        });
                    }
                }
            }
        }
        changed
    }

    /// Takes every texel of `layer` off (all of them for 0), so what's
    /// under shows. Returns whether anything changed.
    pub fn clear(&mut self, layer: usize) -> bool {
        let mut changed = false;
        for texels in self.tiles.values_mut() {
            for texel in texels.iter_mut() {
                for (index, weight) in texel.iter_mut().enumerate() {
                    if (layer == 0 || index + 1 == layer) && *weight > 0 {
                        *weight = 0;
                        changed = true;
                    }
                }
            }
        }
        self.tiles
            .retain(|_, texels| texels.iter().any(|t| t.iter().any(|&w| w > 0)));
        changed
    }

    /// Takes painted layer `layer` (1-based) out, moving the ones after it
    /// down one, as when a PaintLayer is deleted.
    pub fn remove_layer(&mut self, layer: usize) {
        if !(1..=MAX_PAINT_LAYERS).contains(&layer) {
            return;
        }
        for texels in self.tiles.values_mut() {
            for texel in texels.iter_mut() {
                for index in layer - 1..MAX_PAINT_LAYERS - 1 {
                    texel[index] = texel[index + 1];
                }
                texel[MAX_PAINT_LAYERS - 1] = 0;
            }
        }
        self.tiles
            .retain(|_, texels| texels.iter().any(|t| t.iter().any(|&w| w > 0)));
    }

    /// This paint laid over `base`: its layers moved up by `shift` (any
    /// moved past [`MAX_PAINT_LAYERS`] are left out), and where it leaves
    /// its own look showing, `base` shows. For a floor plan wall, whose
    /// rooms' paint (layers 1 to `shift` of `base`) lies under what's
    /// brushed on it. Texels are matched by number, so both should have
    /// the same detail; the result has `base`'s.
    pub fn over(&self, base: &PaintMask, shift: usize) -> PaintMask {
        if base.is_empty() && shift == 0 {
            return self.clone();
        }
        let mut out = base.clone();
        if base.is_empty() {
            out.slice = self.slice;
        }
        for (key, texels) in &self.tiles {
            for ty in 0..TILE {
                for tx in 0..TILE {
                    let painted = texels[texel_index(tx, ty)];
                    if painted.iter().all(|&w| w == 0) {
                        continue;
                    }
                    let (x, y) = (key.x * TILE + tx, key.y * TILE + ty);
                    let under = base.texel_in(key.face, x, y, key.z);
                    let own = 255 - painted.iter().map(|&w| w as u32).sum::<u32>().min(255);
                    out.change_texel(key.face, x, y, key.z, |texel| {
                        let mut next = [0u8; MAX_PAINT_LAYERS];
                        for (layer, &weight) in under.iter().enumerate() {
                            next[layer] = (weight as u32 * own / 255) as u8;
                        }
                        for (layer, &weight) in painted.iter().enumerate() {
                            if let Some(slot) = next.get_mut(layer + shift) {
                                *slot = slot.saturating_add(weight);
                            }
                        }
                        let changed = *texel != next;
                        *texel = next;
                        changed
                    });
                }
            }
        }
        out
    }

    /// The paint as it lies on another box, `bounds` in another frame, at
    /// `detail`: each texel of that box's sides reads this mask where
    /// `map` takes it (its middle and the way its side faces, from the
    /// other frame to this one). For a part baked out of a painted floor
    /// plan wall, whose paint lies in the wall's frame. Only texels with
    /// paint are kept.
    pub fn resampled(
        &self,
        bounds: &Bounds,
        detail: f32,
        map: impl Fn([f32; 3], [f32; 3]) -> ([f32; 3], [f32; 3]),
    ) -> PaintMask {
        let mut out = PaintMask::new(detail);
        let detail = out.detail;
        for face in Face::ALL {
            let (min, max) = bounds.rect(face);
            let depth = bounds.depth(face);
            let x0 = (min[0] * detail).floor() as i32;
            let x1 = (max[0] * detail).ceil() as i32;
            let y0 = (min[1] * detail).floor() as i32;
            let y1 = (max[1] * detail).ceil() as i32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let coords = [(x as f32 + 0.5) / detail, (y as f32 + 0.5) / detail];
                    let (point, normal) = map(face.point(coords, depth), face.direction());
                    let from = Face::facing(normal);
                    let [u, v] = from.coords(point);
                    let weights = self.texel_in(
                        from,
                        (u * self.detail).floor() as i32,
                        (v * self.detail).floor() as i32,
                        self.slice_of(from, point),
                    );
                    if weights.iter().any(|&w| w > 0) {
                        out.change_texel(face, x, y, 0, |texel| {
                            *texel = weights;
                            true
                        });
                    }
                }
            }
        }
        out
    }

    /// The same paint at `detail` texels a unit: each new texel takes the
    /// old texel its middle is in.
    pub fn with_detail(&self, detail: f32) -> PaintMask {
        let detail = clamp_detail(detail);
        if detail == self.detail {
            return self.clone();
        }
        let mut out = PaintMask::new(detail);
        out.slice = self.slice;
        let scale = detail / self.detail;
        for (key, texels) in &self.tiles {
            // The new texels this old tile covers.
            let x0 = ((key.x * TILE) as f32 * scale).floor() as i32;
            let x1 = (((key.x + 1) * TILE) as f32 * scale).ceil() as i32;
            let y0 = ((key.y * TILE) as f32 * scale).floor() as i32;
            let y1 = (((key.y + 1) * TILE) as f32 * scale).ceil() as i32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let ox = ((x as f32 + 0.5) / scale).floor() as i32;
                    let oy = ((y as f32 + 0.5) / scale).floor() as i32;
                    if ox.div_euclid(TILE) != key.x || oy.div_euclid(TILE) != key.y {
                        continue;
                    }
                    let weights = texels[texel_index(ox.rem_euclid(TILE), oy.rem_euclid(TILE))];
                    if weights.iter().any(|&w| w > 0) {
                        out.change_texel(key.face, x, y, key.z, |texel| {
                            *texel = weights;
                            true
                        });
                    }
                }
            }
        }
        out
    }

    /// Lays `weights` on texel (`x`, `y`) of `face` in slice `z`, keeping
    /// each layer's larger weight where it's already painted (paint merged
    /// from several parts into one). Returns whether anything changed.
    pub fn put(&mut self, face: Face, (x, y, z): (i32, i32, i32), weights: Weights) -> bool {
        if weights.iter().all(|&w| w == 0) {
            return false;
        }
        self.change_texel(face, x, y, z, |texel| {
            let before = *texel;
            for (have, &new) in texel.iter_mut().zip(&weights) {
                *have = (*have).max(new);
            }
            // Never more than full between them.
            let total: u32 = texel.iter().map(|&w| w as u32).sum();
            if total > 255 {
                for have in texel.iter_mut() {
                    *have = (*have as u32 * 255 / total) as u8;
                }
            }
            *texel != before
        })
    }

    /// Runs `change` on texel (`x`, `y`) of `face` in slice `z`, making its
    /// tile if it has none and dropping the tile if it ends up empty.
    fn change_texel(
        &mut self,
        face: Face,
        x: i32,
        y: i32,
        z: i32,
        change: impl FnOnce(&mut Weights) -> bool,
    ) -> bool {
        let key = TileKey {
            face,
            x: x.div_euclid(TILE),
            y: y.div_euclid(TILE),
            z,
        };
        let index = texel_index(x.rem_euclid(TILE), y.rem_euclid(TILE));
        let tile = self
            .tiles
            .entry(key)
            .or_insert_with(|| Box::new([[0; MAX_PAINT_LAYERS]; TEXELS_PER_TILE]));
        let changed = change(&mut tile[index]);
        // Only a texel left empty can leave its tile empty.
        if tile[index].iter().all(|&w| w == 0) && tile.iter().all(|t| t.iter().all(|&w| w == 0)) {
            self.tiles.remove(&key);
        }
        changed
    }

    /// The mask as the text a SurfacePaint's `Data` keeps: `SP1:` (or
    /// `SP2:` for a sliced mask, with its slice depth after the detail and
    /// each tile's slice after its place), then base64 of its run-length
    /// packed bytes.
    pub fn encode(&self) -> String {
        if self.tiles.is_empty() {
            return String::new();
        }
        let sliced = self.is_sliced();
        let mut bytes = Vec::with_capacity(12 + self.tiles.len() * (13 + TEXELS_PER_TILE * 7));
        bytes.extend_from_slice(&self.detail.to_le_bytes());
        if sliced {
            bytes.extend_from_slice(&self.slice.to_le_bytes());
        }
        bytes.extend_from_slice(&(self.tiles.len() as u32).to_le_bytes());
        for (key, texels) in &self.tiles {
            bytes.push(key.face.index());
            bytes.extend_from_slice(&key.x.to_le_bytes());
            bytes.extend_from_slice(&key.y.to_le_bytes());
            if sliced {
                bytes.extend_from_slice(&key.z.to_le_bytes());
            }
            // Layer by layer, so runs of one layer's zeros are long.
            for layer in 0..MAX_PAINT_LAYERS {
                bytes.extend(texels.iter().map(|texel| texel[layer]));
            }
        }
        let mut text = String::from(if sliced { SLICED_PREFIX } else { PREFIX });
        text.push_str(&base64_encode(&pack(&bytes)));
        text
    }

    /// The mask `text` holds (from [`encode`](Self::encode)), or an empty
    /// one at `detail` for empty text. `None` for text that isn't a mask.
    pub fn decode(text: &str, detail: f32) -> Option<PaintMask> {
        if text.trim().is_empty() {
            return Some(PaintMask::new(detail));
        }
        let text = text.trim();
        let (body, sliced) = match text.strip_prefix(SLICED_PREFIX) {
            Some(body) => (body, true),
            None => (text.strip_prefix(PREFIX)?, false),
        };
        let bytes = unpack(&base64_decode(body)?)?;
        let mut reader = Reader(&bytes);
        let stored = f32::from_le_bytes(reader.take::<4>()?);
        let mut mask = PaintMask::new(stored);
        if sliced {
            let slice = f32::from_le_bytes(reader.take::<4>()?);
            if !slice.is_finite() || slice <= 0.0 {
                return None;
            }
            mask.slice = slice;
        }
        let count = u32::from_le_bytes(reader.take::<4>()?);
        for _ in 0..count {
            let face = Face::from_index(reader.take::<1>()?[0])?;
            let x = i32::from_le_bytes(reader.take::<4>()?);
            let y = i32::from_le_bytes(reader.take::<4>()?);
            let z = if sliced {
                i32::from_le_bytes(reader.take::<4>()?)
            } else {
                0
            };
            let mut texels = Box::new([[0; MAX_PAINT_LAYERS]; TEXELS_PER_TILE]);
            for layer in 0..MAX_PAINT_LAYERS {
                let row = reader.slice(TEXELS_PER_TILE)?;
                for (texel, &weight) in texels.iter_mut().zip(row) {
                    texel[layer] = weight;
                }
            }
            if texels.iter().any(|t| t.iter().any(|&w| w > 0)) {
                mask.tiles.insert(TileKey { face, x, y, z }, texels);
            }
        }
        let wanted = clamp_detail(detail);
        Some(if wanted == mask.detail {
            mask
        } else {
            mask.with_detail(wanted)
        })
    }
}

/// What a SurfacePaint's `Data` starts with.
const PREFIX: &str = "SP1:";
/// What a sliced mask's `Data` starts with.
const SLICED_PREFIX: &str = "SP2:";

fn clamp_detail(detail: f32) -> f32 {
    if detail.is_finite() {
        detail.clamp(DETAIL_RANGE.0, DETAIL_RANGE.1)
    } else {
        DEFAULT_DETAIL
    }
}

fn texel_index(x: i32, y: i32) -> usize {
    (y * TILE + x) as usize
}

/// Moves `texel` toward `layer` by `amount` (0 to 1), or takes `layer` off
/// by `amount` with `erase`. Rounds toward where it's going, so many light
/// dabs still get there. Returns whether it changed.
fn apply(texel: &mut Weights, layer: usize, amount: f32, erase: bool) -> bool {
    let before = *texel;
    let toward = |weight: u8, target: f32| -> u8 {
        let w = weight as f32;
        let next = w + (target - w) * amount;
        let rounded = if target > w {
            next.ceil()
        } else {
            next.floor()
        };
        rounded.clamp(0.0, 255.0) as u8
    };
    if erase {
        if layer >= 1 {
            texel[layer - 1] = toward(texel[layer - 1], 0.0);
        }
    } else {
        for (index, weight) in texel.iter_mut().enumerate() {
            let target = if index + 1 == layer { 255.0 } else { 0.0 };
            *weight = toward(*weight, target);
        }
        // Rounding up the painted layer and down the rest can't pass 255
        // in all, but keep it so.
        let total: u32 = texel.iter().map(|&w| w as u32).sum();
        if total > 255 && layer >= 1 {
            let others = total - texel[layer - 1] as u32;
            texel[layer - 1] = 255u32.saturating_sub(others) as u8;
        }
    }
    *texel != before
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn slice(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }
}

/// Run-length packing: a byte `n` below 128 is followed by `n + 1` bytes
/// as they are; one from 128 by a byte repeated `n - 125` times (3 to 130).
fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() / 4);
    let mut literal: Vec<u8> = Vec::new();
    let flush = |literal: &mut Vec<u8>, out: &mut Vec<u8>| {
        for chunk in literal.chunks(128) {
            out.push((chunk.len() - 1) as u8);
            out.extend_from_slice(chunk);
        }
        literal.clear();
    };
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        let mut run = 1;
        while i + run < bytes.len() && bytes[i + run] == byte && run < 130 {
            run += 1;
        }
        if run >= 3 {
            flush(&mut literal, &mut out);
            out.push((run + 125) as u8);
            out.push(byte);
            i += run;
        } else {
            literal.push(byte);
            i += 1;
        }
    }
    flush(&mut literal, &mut out);
    out
}

fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(packed.len() * 4);
    let mut i = 0;
    while i < packed.len() {
        let head = packed[i] as usize;
        i += 1;
        if head < 128 {
            let end = i + head + 1;
            out.extend_from_slice(packed.get(i..end)?);
            i = end;
        } else {
            let byte = *packed.get(i)?;
            i += 1;
            out.extend(std::iter::repeat_n(byte, head - 125));
        }
    }
    Some(out)
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for (k, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if k <= chunk.len() {
                out.push(BASE64[(n >> shift & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let value = BASE64.iter().position(|&b| b == c)? as u32;
        buffer = buffer << 6 | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "surface_paint_tests.rs"]
mod tests;
