//! The wear decal generator's drawing tools: a canvas of per-pixel layers
//! (colour, coverage, how deep it sinks, bumps for the normal map,
//! roughness), seeded noise, blurs, strokes along paths with their
//! distance field, cellular cracking and photographed ground.
//!
//! Distances and sizes are in metres; the canvas's `x` runs right and `y`
//! down the picture from its top-left corner.

use std::sync::Arc;

use glam::{Vec2, Vec3};

use crate::debris::Picture;
use crate::rng::Rng;

/// A loose stone lying on a canvas, drawn on it and made a real mesh over
/// the drawing: in metres, its middle, its radius across and how much
/// longer it is along `angle` (radians from the picture's right), and how
/// high it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pebble {
    pub centre: Vec2,
    pub radius: f32,
    pub stretch: f32,
    pub angle: f32,
    pub height: f32,
    pub seed: u64,
}

/// What a decal looks like, pixel by pixel, while it's drawn.
pub(super) struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Metres a pixel.
    pub mpp: f32,
    pub rng: Rng,
    /// Linear colour.
    pub color: Vec<Vec3>,
    /// How much shows, 0 to 1.
    pub alpha: Vec<f32>,
    /// How far below the surface, 0 (at it) to 1 (the decal's `Depth`):
    /// the height map, and the parallax.
    pub sink: Vec<f32>,
    /// Metres above the surface (below where negative), for the normal
    /// map only: what lies on the ground is raised here, not in `sink`.
    pub bump: Vec<f32>,
    pub rough: Vec<f32>,
    /// A photograph's normal map's lean (across, up the picture), added to
    /// the bumps' own.
    pub detail: Vec<Vec2>,
    /// Metres a real mesh of heaped dirt stands up here (`bank.rs`): empty
    /// but for what heaps one.
    pub heap: Vec<f32>,
    /// Loose stones lying on it that are real meshes too
    /// ([`super::bank::pebble_levels`]): empty but for what scatters them.
    pub pebbles: Vec<Pebble>,
    /// The next noise's own numbers.
    salt: u64,
}

impl Canvas {
    /// `width_m` by `height_m` metres at about `mpp` metres a pixel (at
    /// most 2048 pixels on its longer side).
    pub fn new(width_m: f32, height_m: f32, mpp: f32, seed: u64) -> Self {
        let mpp = mpp.max(width_m.max(height_m) / 2048.0);
        let w = ((width_m / mpp).round() as usize).max(8);
        let h = ((height_m / mpp).round() as usize).max(8);
        let n = w * h;
        Self {
            w,
            h,
            mpp,
            rng: Rng::new(seed, 0x00de_ca15),
            color: vec![Vec3::splat(0.2); n],
            alpha: vec![0.0; n],
            sink: vec![0.0; n],
            bump: vec![0.0; n],
            rough: vec![0.85; n],
            detail: vec![Vec2::ZERO; n],
            heap: Vec::new(),
            pebbles: Vec::new(),
            salt: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        }
    }

    pub fn grid(&self) -> Grid {
        Grid {
            w: self.w,
            h: self.h,
            mpp: self.mpp,
        }
    }

    pub fn width_m(&self) -> f32 {
        self.w as f32 * self.mpp
    }

    pub fn height_m(&self) -> f32 {
        self.h as f32 * self.mpp
    }

    /// Pixel `i`'s middle, in metres.
    pub fn at(&self, i: usize) -> Vec2 {
        Vec2::new(
            ((i % self.w) as f32 + 0.5) * self.mpp,
            ((i / self.w) as f32 + 0.5) * self.mpp,
        )
    }

    /// A seed for the next field or shape drawn.
    pub fn salt(&mut self) -> u64 {
        self.salt = self.salt.wrapping_add(0x6A09_E667_F3BC_C909);
        self.salt
    }

    /// Lays `color` over what's there by `a`, with its roughness: where
    /// nothing showed, it shows `color` by `a`.
    pub fn paint(&mut self, i: usize, a: f32, color: Vec3, rough: f32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let under = self.alpha[i] * (1.0 - a);
        let shown = a + under;
        self.color[i] = (color * a + self.color[i] * under) / shown;
        self.rough[i] = (rough * a + self.rough[i] * under) / shown;
        self.alpha[i] = shown;
    }

    /// The photo's lean everywhere, so where the decal shows (but for what
    /// it paints its own) the ground keeps its grain.
    pub fn lay_grain(&mut self, photo: &GroundPhoto, strength: f32) {
        for i in 0..self.w * self.h {
            let p = self.at(i);
            self.detail[i] = photo.read(p).lean * strength;
        }
    }

    /// Lays a stain of `tint` by `amount`, keeping the roughness: grime,
    /// a shadow, damp (over what's there, or on the bare ground).
    pub fn stain(&mut self, i: usize, amount: f32, tint: Vec3) {
        let rough = self.rough[i];
        self.paint(i, amount, tint, rough);
    }

    /// Sinks pixel `i` to at least `depth` (0 to 1) with its bump.
    pub fn dig(&mut self, i: usize, depth: f32, depth_m: f32) {
        let depth = depth.clamp(0.0, 1.0);
        if depth > self.sink[i] {
            self.sink[i] = depth;
        }
        let low = -depth * depth_m;
        if low < self.bump[i] {
            self.bump[i] = low;
        }
    }

    /// Raises pixel `i` to `metres` above the surface (for the normals).
    pub fn raise(&mut self, i: usize, metres: f32) {
        if metres > self.bump[i] {
            self.bump[i] = metres;
        }
    }

    /// Smooth fractal value noise, 0 to 1 (stretched to fill it), with
    /// features about `scale_m` across, `stretch` times longer along
    /// `angle` (radians from the picture's right) than across it.
    pub fn noise_along(
        &mut self,
        scale_m: f32,
        octaves: u32,
        stretch: f32,
        angle: f32,
    ) -> Vec<f32> {
        let seed = self.salt();
        let (sin, cos) = angle.sin_cos();
        let mut field = Vec::with_capacity(self.w * self.h);
        for i in 0..self.w * self.h {
            let p = self.at(i);
            let along = (p.x * cos + p.y * sin) / stretch.max(0.01);
            let across = -p.x * sin + p.y * cos;
            field.push(fbm(along / scale_m, across / scale_m, octaves, seed));
        }
        stretch_to_unit(&mut field);
        field
    }

    pub fn noise(&mut self, scale_m: f32, octaves: u32) -> Vec<f32> {
        self.noise_along(scale_m, octaves, 1.0, 0.0)
    }

    /// One noise value at `p` (metres), unstretched (about 0.15 to 0.85),
    /// for shapes drawn one at a time.
    pub fn noise_at(seed: u64, p: Vec2, scale_m: f32, octaves: u32) -> f32 {
        fbm(p.x / scale_m, p.y / scale_m, octaves, seed)
    }

    /// The pixel indices inside `centre ± reach` (metres), as rows.
    pub fn window(&self, centre: Vec2, reach: Vec2) -> (usize, usize, usize, usize) {
        let x0 = ((centre.x - reach.x) / self.mpp).floor().max(0.0) as usize;
        let y0 = ((centre.y - reach.y) / self.mpp).floor().max(0.0) as usize;
        let x1 = (((centre.x + reach.x) / self.mpp).ceil() as usize + 1).min(self.w);
        let y1 = (((centre.y + reach.y) / self.mpp).ceil() as usize + 1).min(self.h);
        (x0.min(self.w), y0.min(self.h), x1, y1)
    }
}

/// A canvas's pixel layout, to look a field up by place while the canvas
/// itself is being drawn on.
#[derive(Clone, Copy)]
pub(super) struct Grid {
    w: usize,
    h: usize,
    mpp: f32,
}

impl Grid {
    /// The pixel at `p` (metres), if it's on the canvas.
    pub fn index(self, p: Vec2) -> Option<usize> {
        if p.x < 0.0 || p.y < 0.0 {
            return None;
        }
        let (x, y) = ((p.x / self.mpp) as usize, (p.y / self.mpp) as usize);
        (x < self.w && y < self.h).then_some(y * self.w + x)
    }

    /// `field`'s value at `p`, or `outside` off the canvas.
    pub fn read(self, field: &[f32], p: Vec2, outside: f32) -> f32 {
        self.index(p).map_or(outside, |i| field[i])
    }
}

/// Smoothstep from `edge0` to `edge1` (either way round).
pub(super) fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(ix: i64, iy: i64, seed: u64) -> f32 {
    let mut z = (ix as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (iy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn value(x: f32, y: f32, seed: u64) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (x0 as i64, y0 as i64);
    let a = hash(i, j, seed);
    let b = hash(i + 1, j, seed);
    let c = hash(i, j + 1, seed);
    let d = hash(i + 1, j + 1, seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// Fractal value noise at `(x, y)` in features, about 0 to 1.
pub(super) fn fbm(x: f32, y: f32, octaves: u32, seed: u64) -> f32 {
    let (mut total, mut amp, mut norm, mut freq) = (0.0, 1.0, 0.0, 1.0);
    for octave in 0..octaves.max(1) {
        // Each octave turned a little, so no grid lines line up.
        let (s, c) = (0.5 + octave as f32 * 0.9).sin_cos();
        let (u, v) = (x * c - y * s, x * s + y * c);
        total += amp * value(u * freq, v * freq, seed.wrapping_add(octave as u64 * 7919));
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    total / norm
}

/// Stretches `field` so its 1st percentile is 0 and its 99th 1.
fn stretch_to_unit(field: &mut [f32]) {
    if field.is_empty() {
        return;
    }
    let step = (field.len() / 4096).max(1);
    let mut sample: Vec<f32> = field.iter().step_by(step).copied().collect();
    sample.sort_by(f32::total_cmp);
    let lo = sample[sample.len() / 100];
    let hi = sample[sample.len() * 99 / 100];
    let span = (hi - lo).max(1e-6);
    for value in field {
        *value = ((*value - lo) / span).clamp(0.0, 1.0);
    }
}

/// The nearest stroke to each pixel: how far it is, the stroke's
/// half-width there, how far along it and which side.
pub(super) struct Strokes {
    pub dist: Vec<f32>,
    pub half: Vec<f32>,
    pub along: Vec<f32>,
    /// +1 to the stroke's left (seen walking it), -1 to its right.
    pub side: Vec<f32>,
    /// Which stroke (from 1; 0 where none is within reach).
    pub id: Vec<u32>,
    count: u32,
}

impl Strokes {
    pub fn new(canvas: &Canvas) -> Self {
        let n = canvas.w * canvas.h;
        Self {
            dist: vec![f32::MAX; n],
            half: vec![0.0; n],
            along: vec![0.0; n],
            side: vec![1.0; n],
            id: vec![0; n],
            count: 0,
        }
    }

    /// A path through `points` (metres), `half` metres wide at each, and
    /// felt `reach` metres beyond its edge.
    pub fn add(&mut self, canvas: &Canvas, points: &[(Vec2, f32)], reach: f32) {
        if points.len() < 2 {
            return;
        }
        self.count += 1;
        let id = self.count;
        let mut walked = 0.0;
        for pair in points.windows(2) {
            let ((a, ha), (b, hb)) = (pair[0], pair[1]);
            let segment = b - a;
            let length = segment.length();
            if length < 1e-7 {
                continue;
            }
            let direction = segment / length;
            let far = ha.max(hb) + reach;
            let lo = a.min(b) - Vec2::splat(far);
            let hi = a.max(b) + Vec2::splat(far);
            let (x0, y0, x1, y1) = canvas.window((lo + hi) / 2.0, (hi - lo) / 2.0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y * canvas.w + x;
                    let p = Vec2::new((x as f32 + 0.5) * canvas.mpp, (y as f32 + 0.5) * canvas.mpp);
                    let t = ((p - a).dot(direction) / length).clamp(0.0, 1.0);
                    let near = a + segment * t;
                    let d = p.distance(near);
                    let half = ha + (hb - ha) * t;
                    // Measured from the edge, so a wide stroke wins over a
                    // thin one beside it.
                    if d - half < self.dist[i] - self.half[i] && d <= half + reach {
                        self.dist[i] = d;
                        self.half[i] = half;
                        self.along[i] = walked + t * length;
                        self.side[i] = if direction.perp_dot(p - a) >= 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        self.id[i] = id;
                    }
                }
            }
            walked += length;
        }
    }

    /// How far pixel `i` is outside the nearest stroke's edge (negative
    /// inside it); very far where none is near.
    pub fn edge(&self, i: usize) -> f32 {
        if self.id[i] == 0 {
            f32::MAX
        } else {
            self.dist[i] - self.half[i]
        }
    }
}

/// A wandering path from `start` heading `heading` (radians) for
/// `length` metres: it bends with a smooth random turn of up to `wander`
/// radians from its first heading, kinks now and then, and is jagged at
/// the scale of `jag` metres. Its points come every `step` metres with
/// their distance along it.
pub(super) fn wander_path(
    rng: &mut Rng,
    start: Vec2,
    heading: f32,
    length: f32,
    wander: f32,
    jag: f32,
    step: f32,
) -> Vec<(Vec2, f32)> {
    let steps = ((length / step).ceil() as usize).max(2);
    let seed = rng.next();
    let mut points = Vec::with_capacity(steps + 1);
    let mut p = start;
    let mut angle = heading;
    for i in 0..=steps {
        let walked = i as f32 * step;
        points.push((
            p + Vec2::new(rng.range(-jag, jag), rng.range(-jag, jag)),
            walked,
        ));
        // It bends as it goes (a smooth, wandering curvature), kinks now
        // and then, and drifts back toward its first heading so it doesn't
        // curl round on itself.
        let curvature = (fbm(walked / 0.35, 0.0, 3, seed) - 0.5) * 14.0 * wander;
        angle += curvature * step;
        if rng.unit() < 2.5 * step {
            angle += rng.range(-1.0, 1.0) * wander;
        }
        angle += (heading - angle) * (0.9 * step).min(1.0);
        p += Vec2::new(angle.cos(), angle.sin()) * step;
    }
    points
}

/// Calls `visit` for each pixel within `reach` metres of the path through
/// `points` (metres, each with its half-width), with how far it is from
/// the path's middle, how far along, which side (+1 left) and the
/// half-width there. A pixel near two segments is visited for its
/// nearest. For one small shape; [`Strokes`] keeps many.
pub(super) fn along_path(
    canvas: &mut Canvas,
    points: &[(Vec2, f32)],
    reach: f32,
    mut visit: impl FnMut(&mut Canvas, usize, f32, f32, f32, f32),
) {
    if points.len() < 2 {
        return;
    }
    let lo = points
        .iter()
        .fold(Vec2::splat(f32::MAX), |m, (p, _)| m.min(*p));
    let hi = points
        .iter()
        .fold(Vec2::splat(f32::MIN), |m, (p, _)| m.max(*p));
    let widest = points.iter().fold(0.0f32, |m, (_, h)| m.max(*h));
    let far = Vec2::splat(widest + reach);
    let (x0, y0, x1, y1) = canvas.window((lo + hi) / 2.0, (hi - lo) / 2.0 + far);
    let mut lengths = vec![0.0f32];
    for pair in points.windows(2) {
        let last = *lengths.last().unwrap_or(&0.0);
        lengths.push(last + pair[0].0.distance(pair[1].0));
    }
    let mut found = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = Vec2::new((x as f32 + 0.5) * canvas.mpp, (y as f32 + 0.5) * canvas.mpp);
            let mut best = (f32::MAX, 0.0, 1.0, 0.0);
            for (k, pair) in points.windows(2).enumerate() {
                let ((a, ha), (b, hb)) = (pair[0], pair[1]);
                let segment = b - a;
                let length_sq = segment.length_squared().max(1e-12);
                let t = ((p - a).dot(segment) / length_sq).clamp(0.0, 1.0);
                let d = p.distance(a + segment * t);
                let half = ha + (hb - ha) * t;
                if d - half < best.0 - best.3 {
                    let side = if segment.perp_dot(p - a) >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    best = (
                        d,
                        lengths[k] + t * (lengths[k + 1] - lengths[k]),
                        side,
                        half,
                    );
                }
            }
            if best.0 <= best.3 + reach {
                found.push((y * canvas.w + x, best));
            }
        }
    }
    for (i, (d, along, side, half)) in found {
        visit(canvas, i, d, along, side, half);
    }
}

/// Calls `visit` for each pixel near `centre` with its place in a frame
/// turned `angle` radians (x along, y across, metres), out to `reach`.
pub(super) fn around(
    canvas: &Canvas,
    centre: Vec2,
    angle: f32,
    reach: f32,
    mut visit: impl FnMut(usize, Vec2),
) {
    let (x0, y0, x1, y1) = canvas.window(centre, Vec2::splat(reach));
    let (sin, cos) = angle.sin_cos();
    for y in y0..y1 {
        for x in x0..x1 {
            let p =
                Vec2::new((x as f32 + 0.5) * canvas.mpp, (y as f32 + 0.5) * canvas.mpp) - centre;
            visit(
                y * canvas.w + x,
                Vec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos),
            );
        }
    }
}

/// Cellular cracking: for each pixel, how far it is (metres) from the
/// nearest edge between warped cells about `cell_m` across, and which
/// cell it's in.
pub(super) fn cells(canvas: &mut Canvas, cell_m: f32, warp_m: f32) -> (Vec<f32>, Vec<u32>) {
    let seed = canvas.salt();
    let warp_x = canvas.noise(cell_m * 0.9, 3);
    let warp_y = canvas.noise(cell_m * 0.9, 3);
    let n = canvas.w * canvas.h;
    let mut edge = vec![0.0; n];
    let mut id = vec![0u32; n];
    // A jittered grid's sites, each cell's site anywhere in it.
    let site = |cx: i64, cy: i64| {
        Vec2::new(
            (cx as f32 + 0.1 + 0.8 * hash(cx, cy, seed)) * cell_m,
            (cy as f32 + 0.1 + 0.8 * hash(cx, cy, seed ^ 0x5bd1_e995)) * cell_m,
        )
    };
    for i in 0..n {
        let p = canvas.at(i) + Vec2::new(warp_x[i] - 0.5, warp_y[i] - 0.5) * 2.0 * warp_m;
        let (gx, gy) = ((p.x / cell_m).floor() as i64, (p.y / cell_m).floor() as i64);
        let (mut d1, mut d2, mut best) = (f32::MAX, f32::MAX, (0, 0));
        for dy in -1..=1 {
            for dx in -1..=1 {
                let s = site(gx + dx, gy + dy);
                let d = s.distance_squared(p);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    best = (gx + dx, gy + dy);
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
        // The distance to the bisector between the two nearest sites is
        // about half the difference of their distances.
        edge[i] = (d2.sqrt() - d1.sqrt()) * 0.5;
        id[i] = (hash(best.0, best.1, seed ^ 0xabcd) * u32::MAX as f32) as u32;
    }
    (edge, id)
}

/// A photographed surface the decals are made of, at its real size.
#[derive(Clone, Debug)]
pub struct GroundPhoto {
    pub color: Picture,
    pub normal: Picture,
    /// Height, roughness and ambient occlusion, packed as `packing` says.
    pub packed: Picture,
    pub packing: GroundPacking,
    /// Metres one copy covers.
    pub metres: f32,
}

/// Where a photo's packed map keeps each value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundPacking {
    /// Height in red, roughness in green, occlusion in blue (the terrain's).
    HeightRoughAo,
    /// Roughness in red, occlusion in green, no height (the road's and the
    /// built-in materials'): height is read from the occlusion.
    RoughAo,
}

/// One reading of a photo.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ground {
    /// Linear.
    pub color: Vec3,
    pub lean: Vec2,
    pub height: f32,
    pub rough: f32,
}

impl GroundPhoto {
    /// A flat grey stand-in, for a photo the editor couldn't read.
    pub fn plain(color: [u8; 3]) -> Self {
        Self {
            color: Picture::plain(color),
            normal: Picture::plain([128, 128, 255]),
            packed: Picture::plain([128, 220, 255]),
            packing: GroundPacking::HeightRoughAo,
            metres: 2.0,
        }
    }

    /// The photo at `p` (metres).
    pub(super) fn read(&self, p: Vec2) -> Ground {
        let px = |picture: &Picture| sample(picture, p.x / self.metres, p.y / self.metres);
        let color = px(&self.color);
        let n = px(&self.normal) * 2.0 - Vec3::ONE;
        let packed = px(&self.packed);
        let (height, rough) = match self.packing {
            GroundPacking::HeightRoughAo => (packed.x, packed.y),
            // Occlusion lies in a narrow band (about 0.85 to 0.93 in the
            // road's photo): stretched to stand in for height.
            GroundPacking::RoughAo => (((packed.y - 0.82) / 0.12).clamp(0.0, 1.0), packed.x),
        };
        Ground {
            color: color.map(to_linear),
            lean: Vec2::new(n.x, n.y),
            height,
            rough,
        }
    }
}

/// The photos the generator uses, by what they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroundKind {
    Asphalt,
    Concrete,
    Gravel,
    Dirt,
    Mud,
    Sand,
}

impl GroundKind {
    pub const ALL: [GroundKind; 6] = [
        GroundKind::Asphalt,
        GroundKind::Concrete,
        GroundKind::Gravel,
        GroundKind::Dirt,
        GroundKind::Mud,
        GroundKind::Sand,
    ];
}

/// The photos for one generation; a missing one is plain grey.
pub struct Grounds {
    photos: Vec<(GroundKind, Arc<GroundPhoto>)>,
    plain: Arc<GroundPhoto>,
}

impl Grounds {
    pub fn new(photo: impl Fn(GroundKind) -> Option<Arc<GroundPhoto>>) -> Self {
        Self {
            photos: GroundKind::ALL
                .into_iter()
                .filter_map(|kind| Some((kind, photo(kind)?)))
                .collect(),
            plain: Arc::new(GroundPhoto::plain([110, 108, 104])),
        }
    }

    pub(super) fn get(&self, kind: GroundKind) -> &GroundPhoto {
        self.photos
            .iter()
            .find(|(known, _)| *known == kind)
            .map_or(&self.plain, |(_, photo)| photo)
    }
}

/// Between the four nearest pixels, wrapping round: `(u, v)` in copies
/// (`v` down the picture).
fn sample(picture: &Picture, u: f32, v: f32) -> Vec3 {
    let (w, h) = (picture.width as i64, picture.height as i64);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |i: i64, j: i64| {
        let p = picture.pixels[(j.rem_euclid(h) * w + i.rem_euclid(w)) as usize];
        Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0
    };
    let (i, j) = (x0 as i64, y0 as i64);
    let top = at(i, j).lerp(at(i + 1, j), fx);
    let bottom = at(i, j + 1).lerp(at(i + 1, j + 1), fx);
    top.lerp(bottom, fy)
}

pub(super) fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// An sRGB colour (0 to 255 each) as linear.
pub(super) fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    Vec3::new(r as f32, g as f32, b as f32).map(|c| to_linear(c / 255.0))
}

/// A generated wear decal's four maps, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct WearMaps {
    pub width: u32,
    pub height: u32,
    /// sRGB colour, with where it shows in alpha.
    pub color: Vec<[u8; 4]>,
    /// OpenGL normal map: red to the picture's right, green up it.
    pub normal: Vec<[u8; 3]>,
    /// Roughness, 0 (mirror) to 255 (matte).
    pub roughness: Vec<u8>,
    /// Light at the surface, black at the decal's `Depth` below it.
    pub height_map: Vec<u8>,
    /// A bank of dirt heaped against the curb, as a real mesh's levels of
    /// detail (finest first); empty for most kinds.
    pub bank: Vec<super::bank::BankLevel>,
}

/// The steepest slope the normal map leans to (about 72°).
const STEEPEST: f32 = 3.0;

impl Canvas {
    /// Fades everything out over `margin` metres at the picture's edges,
    /// so nothing stops at a straight line, but over `top` at its top edge
    /// (where one against a curb meets it).
    pub fn fade_border(&mut self, margin: f32, top: f32) {
        let (wm, hm) = (self.width_m(), self.height_m());
        for i in 0..self.w * self.h {
            let p = self.at(i);
            let inside = p.x.min(wm - p.x).min(hm - p.y);
            // The outermost pixels clear, so nothing shows at the box's edge.
            let keep = smooth(self.mpp * 1.5, margin, inside).min(smooth(
                self.mpp * 1.5,
                top.max(self.mpp * 2.0),
                p.y,
            ));
            if keep < 1.0 {
                self.alpha[i] *= keep;
                self.sink[i] *= keep;
                self.bump[i] *= keep;
            }
        }
    }

    /// The finished maps.
    pub fn finish(self) -> WearMaps {
        let (w, h) = (self.w, self.h);
        let n = w * h;
        // Where nothing shows, the colour of what does, so its edges don't
        // pick up black as the picture is made smaller.
        let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
        for i in 0..n {
            sum += self.color[i] * self.alpha[i];
            weight += self.alpha[i];
        }
        let mean = if weight > 0.0 {
            sum / weight
        } else {
            Vec3::splat(0.2)
        };
        let mut color = Vec::with_capacity(n);
        let mut normal = Vec::with_capacity(n);
        let mut roughness = Vec::with_capacity(n);
        let mut height_map = Vec::with_capacity(n);
        let bump = |x: usize, y: usize| self.bump[y.min(h - 1) * w + x.min(w - 1)];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let a = self.alpha[i];
                // Bleeds the colour out into the clear, by how much shows.
                let c = mean.lerp(self.color[i], smooth(0.0, 0.05, a));
                color.push([
                    (to_srgb(c.x) * 255.0).round() as u8,
                    (to_srgb(c.y) * 255.0).round() as u8,
                    (to_srgb(c.z) * 255.0).round() as u8,
                    (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]);
                // The slope, in metres a metre; the picture's y runs down,
                // the normal map's green up.
                let dx = (bump(x + 1, y) - bump(x.saturating_sub(1), y))
                    / (self.mpp * (if x == 0 || x == w - 1 { 1.0 } else { 2.0 }));
                let dy = (bump(x, y + 1) - bump(x, y.saturating_sub(1)))
                    / (self.mpp * (if y == 0 || y == h - 1 { 1.0 } else { 2.0 }));
                let mut slope = Vec2::new(-dx, dy);
                if slope.length() > STEEPEST {
                    slope = slope.normalize() * STEEPEST;
                }
                let lean = self.detail[i];
                let m = Vec3::new(slope.x + lean.x, slope.y + lean.y, 1.0).normalize();
                normal.push([
                    ((m.x * 0.5 + 0.5) * 255.0).round() as u8,
                    ((m.y * 0.5 + 0.5) * 255.0).round() as u8,
                    ((m.z * 0.5 + 0.5) * 255.0).round() as u8,
                ]);
                roughness.push((self.rough[i].clamp(0.02, 1.0) * 255.0).round() as u8);
                height_map.push(((1.0 - self.sink[i].clamp(0.0, 1.0)) * 255.0).round() as u8);
            }
        }
        WearMaps {
            width: w as u32,
            height: h as u32,
            color,
            normal,
            roughness,
            height_map,
            bank: Vec::new(),
        }
    }
}
