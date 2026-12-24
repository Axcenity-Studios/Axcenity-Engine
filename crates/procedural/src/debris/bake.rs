//! Each piece of debris gets its own textures, baked once when it's made:
//! the photographed stone or bark laid over its surface (stone from three
//! sides and blended, so it never stretches; bark along the grain), with
//! moss, sand, snow or ash where they'd settle (on faces turned up, in the
//! hollows, in patches, blended by the photographs' heights so the edges
//! look grown rather than painted), shadowed in its cracks and where it
//! meets the ground. Nothing of this is worked out while drawing: the
//! renderer only reads three ordinary maps.

use glam::Vec3;

use super::looks::{Cover, Look, MapSet, Packing};
use super::noise::{fbm, noise};
use super::recipe::{DebrisRecipe, Kind};
use super::rock::{Charts, Grid, RockShape, smoothstep};
use super::wood::{self, Chart, End, Layout, Tube};
use super::{Debris, Form, fungi};

/// A picture, 8 bits a channel, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 3]>,
}

impl Picture {
    /// One colour all over (for tests and missing maps).
    pub fn plain(color: [u8; 3]) -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: vec![color],
        }
    }

    /// Between the four nearest pixels, wrapping round: `(x, y)` in pixels.
    fn sample(&self, x: f32, y: f32) -> Vec3 {
        let (w, h) = (self.width as i64, self.height as i64);
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |i: i64, j: i64| {
            let p = self.pixels[(j.rem_euclid(h) * w + i.rem_euclid(w)) as usize];
            Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0
        };
        let (i, j) = (x0 as i64, y0 as i64);
        let top = at(i, j).lerp(at(i + 1, j), fx);
        let bottom = at(i, j + 1).lerp(at(i + 1, j + 1), fx);
        top.lerp(bottom, fy)
    }
}

/// A photographed surface, decoded ([`MapSet::files`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub color: Picture,
    pub normal: Picture,
    pub packed: Picture,
    pub packing: Packing,
    /// Units one copy covers.
    pub tile: f32,
}

impl Photo {
    /// A flat, featureless grey photo (for tests, and for a set the editor
    /// couldn't read).
    pub fn plain(color: [u8; 3]) -> Self {
        Self {
            color: Picture::plain(color),
            normal: Picture::plain([128, 128, 255]),
            packed: Picture::plain([128, 200, 255]),
            packing: Packing::HeightRoughAo,
            tile: 4.0,
        }
    }

    /// The photo at `(u, v)` (in tiles; `v` up the picture).
    fn at(&self, u: f32, v: f32) -> Read {
        let px = |p: &Picture| p.sample(u * p.width as f32, -v * p.height as f32);
        let color = px(&self.color);
        let n = px(&self.normal) * 2.0 - Vec3::ONE;
        let packed = px(&self.packed);
        let (height, roughness, occlusion) = match self.packing {
            Packing::HeightRoughAo => (packed.x, packed.y, packed.z),
            Packing::Orm => (color.dot(Vec3::splat(1.0 / 3.0)), packed.y, packed.x),
        };
        Read {
            color: color.map(to_linear),
            bump: n,
            height,
            roughness,
            occlusion,
        }
    }
}

/// What one reading of a photo gives.
#[derive(Clone, Copy, Debug, Default)]
struct Read {
    /// Linear.
    color: Vec3,
    /// The normal map's direction: across, up the picture, out.
    bump: Vec3,
    height: f32,
    roughness: f32,
    occlusion: f32,
}

/// A surface's look at one texel, before it's written.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Look1 {
    pub color: Vec3,
    /// How the normal leans off the surface's own, in the world.
    pub lean: Vec3,
    pub height: f32,
    pub roughness: f32,
    pub occlusion: f32,
}

/// The baked maps: colour (sRGB), OpenGL normal map and ORM (occlusion,
/// roughness, metalness 0), all `width` by `height`.
#[derive(Clone, Debug, PartialEq)]
pub struct Baked {
    pub width: u32,
    pub height: u32,
    pub color: Vec<[u8; 3]>,
    pub normal: Vec<[u8; 3]>,
    pub orm: Vec<[u8; 3]>,
}

/// One texel's surface: where it is, its smooth normal, the texture's two
/// directions there (as the renderer works them out) and how open it is.
#[derive(Clone, Copy, Debug)]
struct Spot {
    position: Vec3,
    normal: Vec3,
    across: Vec3,
    up: Vec3,
    occlusion: f32,
    what: What,
}

#[derive(Clone, Copy, Debug)]
enum What {
    /// Stone, with the shape's detail finer than the mesh: its `slope`
    /// (along the surface), how deep in a chip or crack it is (`cavity`, 0
    /// to 1) and how much moss with thickness covers it (`moss`).
    Stone { slope: Vec3, cavity: f32, moss: f32 },
    Bark {
        /// Units round and along the limb.
        round: f32,
        along: f32,
        /// The bark's grain directions in the world.
        grain_across: Vec3,
        grain_up: Vec3,
        radius: f32,
    },
    /// An end's face: rho 0 in the middle to 1 at the bark.
    EndFace {
        rho: f32,
        angle: f32,
        radius: f32,
        broken: bool,
        seed: u64,
        /// How far into a hollow end's rotten pit (0 on the rim, 1 deep).
        rot: f32,
    },
    /// A fungus: on chart `part`, `rho` out from the disc's middle (0 to
    /// 1) and `angle` round.
    Fungus {
        part: fungi::Part,
        rho: f32,
        angle: f32,
        seed: u64,
    },
}

/// Bakes `debris` (grown from `recipe`) with the photographs `photo`
/// hands out (a set it hasn't is plain grey).
pub fn bake(
    debris: &Debris,
    recipe: &DebrisRecipe,
    photo: &(dyn Fn(MapSet) -> Option<Photo> + Sync),
) -> Baked {
    let look = recipe.environment.look();
    let grey = Photo::plain([128, 128, 128]);
    let get = |set: MapSet| photo(set).unwrap_or_else(|| grey.clone());
    let stone = get(look.stone);
    let bark = get(look.bark);
    let cover = look.cover.maps.map(get);
    let (width, height) = debris.texture_size();
    let count = (width * height) as usize;
    let mut color = vec![[0u8; 3]; count];
    let mut normal = vec![[128u8, 128, 255]; count];
    let mut orm = vec![[255u8, 230, 0]; count];
    // Which chart each texel is in, for wood (rocks' charts tile the whole
    // texture).
    let charts: Option<Vec<i32>> = match &debris.form {
        Form::Wood { layout, .. } => Some(wood_charts(layout)),
        Form::Rock { .. } => None,
    };
    let ground = debris.lowest();
    let tone_seed = recipe.seed ^ 0x70E5;
    let painter = Painter {
        recipe,
        look: &look,
        stone: &stone,
        bark: &bark,
        cover: cover.as_ref(),
        tone_seed,
        scale: recipe.size.max(1e-3),
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    let rows = (height as usize).div_ceil(threads);
    let row_len = width as usize;
    std::thread::scope(|scope| {
        let chunks = color
            .chunks_mut(rows * row_len)
            .zip(normal.chunks_mut(rows * row_len))
            .zip(orm.chunks_mut(rows * row_len))
            .enumerate();
        for (chunk, ((color, normal), orm)) in chunks {
            let painter = &painter;
            let charts = charts.as_ref();
            scope.spawn(move || {
                for (k, out) in color.iter_mut().enumerate() {
                    let index = chunk * rows * row_len + k;
                    let (x, y) = ((index % row_len) as u32, (index / row_len) as u32);
                    let spot = match &debris.form {
                        Form::Rock {
                            shape,
                            grid,
                            charts,
                        } => Some(rock_spot(shape, grid, charts, x, y)),
                        Form::Wood {
                            tubes,
                            fungi,
                            layout,
                        } => {
                            let chart = charts.map_or(-1, |c| c[index]);
                            wood_spot(tubes, fungi, layout, chart, x, y, ground)
                        }
                    };
                    let Some(spot) = spot else {
                        // Between wood's charts: the bark's colour, so far
                        // smaller copies of the texture don't bleed black.
                        let fill = painter.bark.color.sample(0.5, 0.5).map(to_linear)
                            * Vec3::from(look.bark_tint);
                        *out = encode_color(fill);
                        continue;
                    };
                    let (c, n, o) = painter.paint(&spot);
                    *out = c;
                    normal[k] = n;
                    orm[k] = o;
                }
            });
        }
    });
    Baked {
        width,
        height,
        color,
        normal,
        orm,
    }
}

struct Painter<'a> {
    recipe: &'a DebrisRecipe,
    look: &'a Look,
    stone: &'a Photo,
    bark: &'a Photo,
    cover: Option<&'a Photo>,
    tone_seed: u64,
    /// The debris's size, for how big its colour patches are.
    scale: f32,
}

impl Painter<'_> {
    /// One texel's colour, normal map and ORM.
    fn paint(&self, spot: &Spot) -> ([u8; 3], [u8; 3], [u8; 3]) {
        let recipe = self.recipe;
        let look = self.look;
        let base = match spot.what {
            What::Stone { slope, cavity, .. } => {
                let mut stone = self.stone_at(spot);
                // The shape's own chips and cracks, over the photograph's.
                stone.lean -= slope;
                stone.height -= 0.35 * cavity;
                stone.occlusion *= 1.0 - 0.45 * cavity;
                stone.color *= 1.0 - 0.25 * cavity;
                stone
            }
            What::Bark {
                round,
                along,
                grain_across,
                grain_up,
                radius,
            } => {
                // Thin twigs have finer bark.
                let tile = self.bark.tile * (radius / 0.4).clamp(0.15, 1.0);
                // Round a stump's or a big log's trunk the photo repeats
                // many times over, which reads as even, machined flutes:
                // its grooves waver, a second copy at another scale is
                // mixed in patches, and the relief is gentler.
                let big = smoothstep(0.6, 1.4, radius);
                let waver = noise(Vec3::new(along * 0.35, round * 0.12, 3.1), 0xBA4C) * tile * 0.6;
                let mut read = self.bark.at((round + waver * big) / tile, along / tile);
                if big > 0.0 {
                    let other = self
                        .bark
                        .at(round * 0.63 / tile + 0.37, along * 0.81 / tile + 0.21);
                    let patch = big
                        * 0.5
                        * smoothstep(
                            -0.3,
                            0.4,
                            noise(Vec3::new(round * 0.3, along * 0.3, 7.7), 0x5EED),
                        );
                    read.color = read.color.lerp(other.color, patch);
                    read.bump = read.bump.lerp(other.bump, patch);
                    read.height += (other.height - read.height) * patch;
                }
                let bark = Look1 {
                    color: read.color * Vec3::from(look.bark_tint),
                    lean: (grain_across * read.bump.x + grain_up * read.bump.y)
                        * 1.2
                        * (1.0 - 0.35 * big),
                    height: read.height,
                    roughness: read.roughness,
                    occlusion: read.occlusion,
                };
                let mut bark = self.peel(bark, round, along, radius, grain_across);
                // Sticks and twigs dry out and weather paler than a
                // trunk's bark, a warm grey-brown: about 1.5 cm across and
                // under.
                let thin = smoothstep(0.25, 0.04, radius);
                if thin > 0.0 {
                    let weathered = Vec3::new(0.22, 0.16, 0.1) * (0.75 + 0.5 * read.height);
                    bark.color = bark.color.lerp(weathered, 0.3 * thin) * (1.0 + 0.15 * thin);
                }
                bark
            }
            What::EndFace {
                rho,
                angle,
                radius,
                broken,
                seed,
                rot,
            } => {
                let grain = end_grain(look, rho, angle, radius, broken, seed, spot);
                rotten(grain, rot, rho, angle, seed)
            }
            What::Fungus {
                part,
                rho,
                angle,
                seed,
            } => {
                let (color, height, roughness) = fungi::paint(part, rho, angle, seed);
                Look1 {
                    color,
                    lean: Vec3::ZERO,
                    height,
                    roughness,
                    occlusion: 1.0,
                }
            }
        };
        // Broad, soft patches of lighter and darker colour, each piece its
        // own.
        let tone = 1.0 + 0.1 * fbm(spot.position * (2.5 / self.scale), self.tone_seed, 2);
        let mut color = base.color * Vec3::from(recipe.tint) * tone;
        let mut lean = base.lean;
        let mut roughness = base.roughness;
        if matches!(spot.what, What::Stone { .. }) {
            color *= Vec3::from(look.stone_tint);
            roughness *= look.stone_roughness;
        }
        let occlusion = spot.occlusion;
        // Nothing settles on fungi: they'd be lost under it.
        let fungus = matches!(spot.what, What::Fungus { .. });
        // Where the moss has thickness, it's moss all over.
        let thick = match spot.what {
            What::Stone { moss, .. } => smoothstep(0.35, 0.6, moss),
            _ => 0.0,
        };
        let w = if fungus {
            0.0
        } else {
            cover_share(
            &look.cover,
            recipe.cover,
            spot,
            base.height,
            self.cover_height(spot),
            recipe.seed,
            self.scale,
            )
            .max(thick)
                // Thin wood fell too recently to grow much: moss starts on
                // limbs over about 2 cm across and covers logs.
                * match spot.what {
                    What::Bark { radius, .. } => smoothstep(0.02, 0.2, radius),
                    _ => 1.0,
                }
        };
        if w > 0.0 {
            let (cover_color, cover_lean, cover_rough) = self.cover_at(spot);
            color = color.lerp(cover_color, w);
            lean = lean.lerp(cover_lean, w);
            roughness = roughness + (cover_rough - roughness) * w;
        }
        // Bark's underside: damp, earth-stained where it lies on the
        // soil, green with algae and moss where moss grows.
        if matches!(spot.what, What::Bark { .. }) {
            let under = smoothstep(0.2, -0.7, spot.normal.y);
            if under > 0.0 {
                let stain = if look.cover.maps == Some(MapSet::Moss) {
                    Vec3::new(0.03, 0.042, 0.012)
                } else {
                    Vec3::new(0.05, 0.036, 0.022)
                };
                color = color.lerp(stain, under * 0.4);
                roughness = roughness.max(0.9 * under + roughness * (1.0 - under));
            }
        }
        // Cracks and the ground's shadow darken the colour a little too
        // (the occlusion map does the rest while drawing: more here
        // reads as black smears).
        color *= 1.0 - 0.15 * (1.0 - occlusion);
        let n = (spot.normal + lean).normalize_or(spot.normal);
        let tangent = Vec3::new(n.dot(spot.across), n.dot(spot.up), n.dot(spot.normal));
        let normal = (tangent.normalize_or(Vec3::Z) * 0.5 + Vec3::splat(0.5)) * 255.0;
        let ao = (occlusion * base.occlusion.powf(0.7)).clamp(0.0, 1.0);
        (
            encode_color(color),
            normal.round().to_array().map(|c| c.clamp(0.0, 255.0) as u8),
            [
                (ao * 255.0).round() as u8,
                (roughness.clamp(0.04, 1.0) * 255.0).round() as u8,
                0,
            ],
        )
    }

    /// `bark` where it's still on, else the bare, weathered wood under it:
    /// dead wood loses its bark in patches that run along the grain (all
    /// of it, on driftwood), the bare wood grey and finely grooved, a dark
    /// line where the bark's edge lifts.
    fn peel(&self, bark: Look1, round: f32, along: f32, radius: f32, grain_across: Vec3) -> Look1 {
        // A stump's bark mostly holds (its roots are under the soil's
        // damp): about half the bare patches of a fallen limb.
        let peeled = if self.recipe.kind == Kind::Stump {
            self.look.peeled * 0.45
        } else {
            self.look.peeled
        };
        if peeled <= 0.0 {
            return bark;
        }
        let r = radius.max(0.02);
        // Patches about a radius round and four along.
        let patch = fbm(
            Vec3::new(round / (r * 1.2), along / (r * 4.0), 0.37),
            self.tone_seed ^ 0x9EE1,
            3,
        );
        let edge = patch + (peeled * 2.0 - 1.0) * 0.75;
        let bare = smoothstep(-0.04, 0.04, edge);
        if bare <= 0.0 {
            return bark;
        }
        // Fibres along the grain: fine grooves round the limb.
        let fibre = noise(
            Vec3::new(round / 0.012, along / 0.4, 0.5),
            self.tone_seed ^ 0x9EE2,
        );
        let streak = noise(
            Vec3::new(round / 0.05, along / 2.0, 1.5),
            self.tone_seed ^ 0x9EE3,
        );
        let color = Vec3::from(self.look.bare_wood) * (0.78 + 0.18 * fibre + 0.25 * streak);
        let wood = Look1 {
            color,
            lean: grain_across * fibre * 0.25,
            height: 0.35 + 0.1 * fibre,
            roughness: 0.85,
            occlusion: 0.95,
        };
        // The bark's lifted edge throws a thin shadow.
        let lip = 1.0 - smoothstep(0.0, 0.1, (edge - 0.04).abs()) * 0.45;
        let mut out = bark;
        out.color = bark.color.lerp(wood.color, bare) * lip;
        out.lean = bark.lean.lerp(wood.lean, bare);
        out.height = bark.height + (wood.height - bark.height) * bare;
        out.roughness = bark.roughness + (wood.roughness - bark.roughness) * bare;
        out.occlusion = bark.occlusion + (wood.occlusion - bark.occlusion) * bare;
        out
    }

    /// The stone, read from three sides and blended by which way the
    /// surface faces.
    fn stone_at(&self, spot: &Spot) -> Look1 {
        triplanar(self.stone, spot.position, spot.normal, self.stone.tile)
    }

    fn cover_height(&self, spot: &Spot) -> f32 {
        if self.look.cover.maps == Some(MapSet::Moss) {
            return moss_at(spot.position, self.tone_seed).height;
        }
        match self.cover {
            Some(cover) => {
                let read = triplanar(cover, spot.position, spot.normal, cover.tile);
                read.height
            }
            None => 0.5 + 0.2 * noise(spot.position * 9.0, self.tone_seed),
        }
    }

    fn cover_at(&self, spot: &Spot) -> (Vec3, Vec3, f32) {
        let tint = Vec3::from(self.look.cover.tint);
        if self.look.cover.maps == Some(MapSet::Moss) {
            let moss = match spot.what {
                What::Stone { .. } => moss_at(spot.position, self.tone_seed),
                _ => wood_moss_at(spot.position, self.tone_seed),
            };
            return (moss.color * tint, moss.lean, moss.roughness);
        }
        match self.cover {
            Some(cover) => {
                let read = triplanar(cover, spot.position, spot.normal, cover.tile);
                (read.color * tint, read.lean * 0.7, read.roughness)
            }
            // Ash: a plain fine dust.
            None => {
                let grain = 1.0 + 0.12 * noise(spot.position * 14.0, self.tone_seed ^ 9);
                (tint * grain, Vec3::ZERO, 0.95)
            }
        }
    }
}

/// How a moss looks: its colours from the gaps between cushions to their
/// tips, its dry patches, and how strongly its cushions shade.
struct MossColors {
    gap: Vec3,
    deep: Vec3,
    tip: Vec3,
    dry: Vec3,
    /// Heights over which the gaps turn deep green, and deep to tips.
    deep_band: (f32, f32),
    tip_band: (f32, f32),
    /// How much the dry patches take over (0 to 1).
    dry_share: f32,
    /// How much the tone drifts along the piece (0 for none).
    drift: f32,
    /// How far the cushions' slopes lean the normal.
    lean: f32,
}

impl MossColors {
    /// Whether the cushions get a grain of fine tufts in their colour and
    /// shading: the wood's, whose soft colours alone read as paint.
    fn grained(&self) -> bool {
        self.lean > 0.03
    }
}

/// Moss on stone (and on scans): olive to yellow-green, like the forest
/// floor's moss patches (Paul approved the mossy rocks with it).
const STONE_MOSS: MossColors = MossColors {
    gap: Vec3::new(0.012, 0.018, 0.004),
    deep: Vec3::new(0.038, 0.058, 0.006),
    tip: Vec3::new(0.15, 0.175, 0.02),
    dry: Vec3::new(0.15, 0.14, 0.035),
    deep_band: (0.15, 0.45),
    tip_band: (0.5, 0.85),
    dry_share: 0.3,
    drift: 0.0,
    lean: 0.02,
};

/// Moss on wood: soft olive-brown, red about as strong as green, with
/// shallow gaps and a slow drift of tone so the cushions don't read as one
/// stamp repeated (the stone moss read neon green and blotchy over a whole
/// fallen log in Paul's taiga shots). Its cushions shade six times as
/// strongly as they did and carry a grain of fine tufts, as at a lean of
/// 0.01 with no grain the log's moss read as flat green paint (the swamp's
/// round 8 shots).
const WOOD_MOSS: MossColors = MossColors {
    gap: Vec3::new(0.03, 0.028, 0.01),
    deep: Vec3::new(0.068, 0.065, 0.017),
    tip: Vec3::new(0.125, 0.12, 0.026),
    dry: Vec3::new(0.13, 0.105, 0.04),
    deep_band: (0.1, 0.4),
    tip_band: (0.45, 0.9),
    dry_share: 0.4,
    drift: 0.1,
    lean: 0.06,
};

/// Moss grown on stone, made here rather than read from a photograph (the
/// scan is moss flattened on wood, streaked and smooth): small cushions
/// a few centimetres across with dark gaps between them, fuzz on each,
/// brighter yellow-green where they stand up and drier, browner patches.
pub(super) fn moss_at(p: Vec3, seed: u64) -> Look1 {
    moss_with(p, seed, &STONE_MOSS)
}

/// The same cushions grown on bark, in [`WOOD_MOSS`]'s softer colours.
pub(super) fn wood_moss_at(p: Vec3, seed: u64) -> Look1 {
    moss_with(p, seed, &WOOD_MOSS)
}

fn moss_with(p: Vec3, seed: u64, look: &MossColors) -> Look1 {
    // Cushions about 0.12 units (4 cm) across.
    let cushions = |p: Vec3| fbm(p * 8.0, seed ^ 0x3055, 3);
    let clump = cushions(p);
    let fuzz = noise(p * 60.0, seed ^ 0x3056);
    let height = (0.5 + 0.42 * clump + 0.08 * fuzz).clamp(0.0, 1.0);
    let mut color = look.gap.lerp(
        look.deep,
        smoothstep(look.deep_band.0, look.deep_band.1, height),
    );
    color = color.lerp(
        look.tip,
        smoothstep(look.tip_band.0, look.tip_band.1, height),
    );
    let dryness = smoothstep(0.2, 0.8, noise(p * 1.8 + Vec3::splat(0.37), seed ^ 0x3057));
    color = color.lerp(look.dry, dryness * look.dry_share);
    if look.drift > 0.0 {
        color *= 1.0 + look.drift * noise(p * 0.6 + Vec3::splat(0.71), seed ^ 0x3058);
    }
    // Velvety rather than speckled: the fuzz only stirs the colour, more
    // where the cushions are grained.
    let grain = if look.grained() {
        noise(p * 40.0, seed ^ 0x3059)
    } else {
        0.0
    };
    color *= 0.95 + 0.1 * fuzz + 0.12 * grain;
    // The cushions' slopes, as a lean of the normal.
    let h = 0.01;
    let slope = Vec3::new(
        cushions(p + Vec3::X * h) - cushions(p - Vec3::X * h),
        cushions(p + Vec3::Y * h) - cushions(p - Vec3::Y * h),
        cushions(p + Vec3::Z * h) - cushions(p - Vec3::Z * h),
    ) / (2.0 * h);
    // The grain's own slopes: tufts about a centimetre across (three
    // texels at Medium detail).
    let tufts = if look.grained() {
        let g = |p: Vec3| noise(p * 40.0, seed ^ 0x3059);
        let h = 0.006;
        Vec3::new(
            g(p + Vec3::X * h) - g(p - Vec3::X * h),
            g(p + Vec3::Y * h) - g(p - Vec3::Y * h),
            g(p + Vec3::Z * h) - g(p - Vec3::Z * h),
        ) / (2.0 * h)
            * 0.004
    } else {
        Vec3::ZERO
    };
    Look1 {
        color,
        lean: -slope * look.lean - tufts,
        height,
        roughness: 0.95,
        occlusion: 0.75 + 0.25 * height,
    }
}

/// `photo` read along the three axes at `p` and blended by `n`, the
/// normal map's leans turned into the world (each side's picture laid so
/// it isn't mirrored seen from outside).
pub(super) fn triplanar(photo: &Photo, p: Vec3, n: Vec3, tile: f32) -> Look1 {
    let w = n.abs().powf(4.0);
    let w = w / w.element_sum().max(1e-6);
    let mut out = Look1::default();
    let s = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    let sides = [
        // Seen along X: across is -Z for +X, +Z for -X; up is +Y.
        (w.x, Vec3::new(0.0, 0.0, -s(n.x)), Vec3::Y),
        // Along Y: across +X, up -Z for +Y, +Z for -Y.
        (w.y, Vec3::X, Vec3::new(0.0, 0.0, -s(n.y))),
        // Along Z: across +X for +Z, -X for -Z; up +Y.
        (w.z, Vec3::new(s(n.z), 0.0, 0.0), Vec3::Y),
    ];
    for (weight, across, up) in sides {
        if weight < 1e-3 {
            continue;
        }
        let read = photo.at(p.dot(across) / tile, p.dot(up) / tile);
        out.color += read.color * weight;
        out.lean += (across * read.bump.x + up * read.bump.y) * weight;
        out.height += read.height * weight;
        out.roughness += read.roughness * weight;
        out.occlusion += read.occlusion * weight;
    }
    out
}

/// How much of `spot` the cover takes, 0 to 1.
/// Where the cover lies on a surface at `p` whose normal rises `up`, open
/// to the sky by `occlusion`, 0 to 1, before the photographs' heights
/// blend its edge: on faces turned up and in hollows, in patches.
pub(super) fn cover_top(
    cover: &Cover,
    recipe_cover: f32,
    p: Vec3,
    up: f32,
    occlusion: f32,
    seed: u64,
    scale: f32,
) -> f32 {
    let amount = cover.amount * recipe_cover * 2.0;
    if amount <= 1e-3 {
        return 0.0;
    }
    // Patches about a third of the piece across (and no bigger than a few
    // units), different for every seed.
    let patch_scale = 3.0 / scale.clamp(0.2, 6.0);
    let patch = fbm(p * patch_scale, seed ^ 0xC0FE, 3)
        // A ragged fringe, finer than the patches.
        + 0.22 * fbm(p * 7.0, seed ^ 0xF219, 2);
    // The cover reaches further down the sides the more there is.
    let reach = 1.0 - 1.6 * amount.min(1.0);
    let soft = 0.08 + 0.3 * cover.softness;
    let top = smoothstep(
        reach - soft,
        reach + soft,
        up + patch * cover.patchiness * 0.6,
    );
    let hollow = ((1.0 - occlusion) * 2.2).clamp(0.0, 1.0) * amount.min(1.0);
    let w = cover.on_top * top + (1.0 - cover.on_top) * top.max(hollow).max(top * 0.5);
    // Patchy covers come in islands.
    (w * (1.0 - cover.patchiness * smoothstep(0.1, -0.3, patch) * 0.9)).max(0.0)
}

fn cover_share(
    cover: &Cover,
    recipe_cover: f32,
    spot: &Spot,
    stone_height: f32,
    cover_height: f32,
    seed: u64,
    scale: f32,
) -> f32 {
    let w = cover_top(
        cover,
        recipe_cover,
        spot.position,
        spot.normal.y,
        spot.occlusion,
        seed,
        scale,
    );
    if w <= 0.0 {
        return 0.0;
    }
    // Blended by height: the cover first fills where the stone is low.
    let edge = 0.06 + 0.5 * cover.softness;
    let b = (w * 2.0 - 1.0) + (cover_height - stone_height) * (1.0 - cover.softness * 0.7);
    smoothstep(-edge, edge, b)
}

/// A hollow stump's pit (`rot` 0 on the rim to 1 deep in it): soft,
/// crumbling dark-brown wood, darker and damper the deeper, in its shadow.
fn rotten(grain: Look1, rot: f32, rho: f32, angle: f32, seed: u64) -> Look1 {
    if rot <= 0.0 {
        return grain;
    }
    let crumb =
        0.6 * noise(
            Vec3::new(angle.cos() * 6.0, angle.sin() * 6.0, rho * 12.0),
            seed ^ 0x40C,
        ) + 0.4
            * noise(
                Vec3::new(angle.cos() * 20.0, angle.sin() * 20.0, rho * 30.0),
                seed ^ 0x40D,
            );
    let mut color = Vec3::new(0.11, 0.075, 0.05) * (0.7 + 0.5 * crumb.abs());
    color *= 1.0 - 0.45 * rot;
    Look1 {
        color: grain.color.lerp(color, rot),
        lean: grain.lean,
        height: grain.height * (1.0 - rot) + (0.4 + 0.3 * crumb) * rot,
        roughness: grain.roughness.max(0.95 * rot),
        occlusion: grain.occlusion * (1.0 - 0.5 * rot),
    }
}

/// The face of a sawn or broken end: growth rings, a darker heart, the
/// bark's rim, cracks out from the middle; splintered fibres when broken.
fn end_grain(
    look: &Look,
    rho: f32,
    angle: f32,
    radius: f32,
    broken: bool,
    seed: u64,
    spot: &Spot,
) -> Look1 {
    let heart = Vec3::from(look.heartwood);
    // Rings about 4 mm (0.011 units) apart, wavering.
    let wobble = 0.6 * noise(Vec3::new(angle.cos(), angle.sin(), rho) * 2.0, seed);
    let ring = 0.5 + 0.5 * ((rho * radius / 0.011 + wobble) * std::f32::consts::TAU).sin();
    let mut color = heart * (0.82 + 0.2 * ring);
    // Darker heartwood, lighter sapwood.
    color *= 0.88 + 0.22 * smoothstep(0.2, 0.75, rho);
    let mut roughness = 0.75;
    let mut height = 0.5 + 0.1 * ring;
    if broken {
        // Torn fibres: coarse bundles and fine strands.
        let fibre = 0.6 * noise(Vec3::new(angle * 20.0, rho * 8.0, 0.0), seed ^ 0xF1)
            + 0.4 * noise(Vec3::new(angle * 60.0, rho * 25.0, 0.0), seed ^ 0xF3);
        // Weathered, greyer and darker than fresh wood, dark between strands.
        let fresh = heart * (0.55 + 0.4 * fibre).max(0.2);
        let grey = Vec3::splat(fresh.dot(Vec3::new(0.3, 0.59, 0.11)));
        color = fresh.lerp(grey, 0.3);
        roughness = 0.95;
        height = 0.5 + 0.3 * fibre;
    } else {
        // Cracks running out from the middle.
        let crack = noise(Vec3::new(angle * 3.0, rho * 1.5, 0.3), seed ^ 0xC4).abs();
        color *= 1.0 - 0.5 * (1.0 - smoothstep(0.0, 0.05, crack)) * smoothstep(0.1, 0.4, rho);
    }
    // The bark's rim.
    let rim = smoothstep(0.9, 0.97, rho);
    color = color.lerp(heart * 0.35, rim);
    let _ = spot;
    Look1 {
        color,
        lean: Vec3::ZERO,
        height,
        roughness,
        occlusion: 1.0,
    }
}

/// A rock's texel: its face and place on the face, then the grid there.
fn rock_spot(shape: &RockShape, grid: &Grid, charts: &Charts, x: u32, y: u32) -> Spot {
    let (face, a, b) = charts.angles(x, y);
    let n = grid.cells as f32;
    let m = grid.margin as f32;
    let gi = (a + 1.0) * 0.5 * n + m;
    let gj = (b + 1.0) * 0.5 * n + m;
    let here = grid.sample(face, gi, gj);
    let along_a =
        grid.sample(face, gi + 0.5, gj).position - grid.sample(face, gi - 0.5, gj).position;
    let normal = here.normal;
    let across = along_a
        .reject_from_normalized(normal)
        .normalize_or(normal.any_orthonormal_vector());
    // The renderer's up: the normal crossed with the tangent (the faces'
    // grids are laid so that's toward +b, up the texture).
    let up = normal.cross(across);
    Spot {
        position: here.position,
        normal,
        across,
        up,
        occlusion: here.occlusion,
        what: What::Stone {
            slope: shape.fine_slope(here.position, normal),
            cavity: (-shape.fine_at(here.position) / shape.fine_depth()).clamp(0.0, 1.0),
            moss: here.moss,
        },
    }
}

/// For each texel, which wood chart (in tube order: bark, start, end of
/// each) it's in or in the gutter of, or -1.
fn wood_charts(layout: &Layout) -> Vec<i32> {
    let size = layout.size as usize;
    let mut map = vec![-1i32; size * size];
    let g = layout.gutter;
    let mark = |map: &mut Vec<i32>, chart: &Chart, id: i32| {
        let x0 = (chart.x - g).floor().max(0.0) as usize;
        let y0 = (chart.y - g).floor().max(0.0) as usize;
        let x1 = ((chart.x + chart.w + g).ceil() as usize).min(size);
        let y1 = ((chart.y + chart.h + g).ceil() as usize).min(size);
        for y in y0..y1 {
            for x in x0..x1 {
                map[y * size + x] = id;
            }
        }
    };
    for (k, tube) in layout.tubes.iter().enumerate() {
        for piece in &tube.bark {
            mark(&mut map, &piece.chart, (k * 3) as i32);
        }
        for (part, chart) in [(1, tube.start), (2, tube.end)] {
            let Some(chart) = chart else { continue };
            mark(&mut map, &chart, (k * 3 + part) as i32);
        }
    }
    for (part, chart) in layout.fungi.iter().flatten().enumerate() {
        mark(&mut map, chart, (layout.tubes.len() * 3 + part) as i32);
    }
    map
}

/// A wood texel, from its chart.
fn wood_spot(
    tubes: &[Tube],
    fungi: &[fungi::Fungus],
    layout: &Layout,
    chart: i32,
    x: u32,
    y: u32,
    ground: f32,
) -> Option<Spot> {
    if chart < 0 {
        return None;
    }
    if chart as usize >= tubes.len() * 3 {
        return fungus_spot(fungi, layout, chart as usize - tubes.len() * 3, x, y);
    }
    let (k, part) = (chart as usize / 3, chart as usize % 3);
    let tube = &tubes[k];
    let charts = &layout.tubes[k];
    let (c, (s, t)) = match part {
        0 => {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let point = charts.bark_point(x, y);
            let c = charts
                .bark
                .iter()
                .find(|piece| {
                    let c = &piece.chart;
                    x >= c.x - layout.gutter
                        && x <= c.x + c.w + layout.gutter
                        && y >= c.y - layout.gutter
                        && y <= c.y + c.h + layout.gutter
                })
                .map_or(charts.bark[0].chart, |piece| piece.chart);
            (c, point)
        }
        1 => {
            let c = charts.start?;
            (c, c.point(x as f32 + 0.5, y as f32 + 0.5))
        }
        _ => {
            let c = charts.end?;
            (c, c.point(x as f32 + 0.5, y as f32 + 0.5))
        }
    };
    let open = |p: Vec3, n: Vec3, r: f32| {
        let under = 0.6 + 0.4 * smoothstep(-0.8, 0.6, n.y);
        let near = 0.7 + 0.3 * smoothstep(ground, ground + 2.0 * r.max(1e-3), p.y);
        under * near
    };
    if part == 0 {
        // Bark: s round, t along.
        let t = t.clamp(0.0, 1.0);
        let angle = s.rem_euclid(1.0) * std::f32::consts::TAU;
        let (p, (n, b), r, dir) = tube.at(t);
        let tip = if tube.end == End::Tip {
            wood::tip_shape(t)
        } else {
            1.0
        };
        let radial = n * angle.cos() + b * angle.sin();
        let relief = 1.0 + tube.bark_relief(t, angle);
        let position = p + radial * r * relief * tip;
        let around = (-n * angle.sin() + b * angle.cos()).normalize_or(b);
        let normal = radial;
        // The renderer's directions: texture across and up.
        let (across, up) = if c.turned {
            // Across the texture runs along the limb, down runs round it.
            (dir, -around)
        } else {
            (around, -dir)
        };
        return Some(Spot {
            position,
            normal,
            across: across.reject_from_normalized(normal).normalize_or(dir),
            up: up.reject_from_normalized(normal).normalize_or(around),
            occlusion: open(position, normal, r),
            what: What::Bark {
                round: s * std::f32::consts::TAU * tube.mean_radius(),
                along: t * tube.length(),
                grain_across: around,
                grain_up: dir,
                radius: tube.mean_radius(),
            },
        });
    }
    // An end's face: (s, t) across it.
    let at_start = part == 1;
    let (p, (n, b), r, dir) = tube.at(if at_start { 0.0 } else { 1.0 });
    let outward = if at_start { -dir } else { dir };
    let (dx, dy) = (s * 2.0 - 1.0, t * 2.0 - 1.0);
    let rho = (dx * dx + dy * dy).sqrt().min(1.05);
    let angle = dy.atan2(dx);
    let end = if at_start { tube.start } else { tube.end };
    let broken = end == End::Broken;
    let hollow = !at_start && tube.hollow > 0.0;
    let place = |rho: f32, angle: f32| {
        let (out, stand) = wood::face_shape(tube, at_start, end, rho.min(1.05), angle);
        p + (n * angle.cos() + b * angle.sin()) * r * out + outward * stand
    };
    let position = place(rho, angle);
    let normal = if broken || hollow {
        let e = 0.02;
        let (x0, y0) = (rho * angle.cos(), rho * angle.sin());
        let at = |x: f32, y: f32| place((x * x + y * y).sqrt(), y.atan2(x));
        let du = at(x0 + e, y0) - at(x0 - e, y0);
        let dv = at(x0, y0 + e) - at(x0, y0 - e);
        let mut nn = du.cross(dv).normalize_or(outward);
        if nn.dot(outward) < 0.0 {
            nn = -nn;
        }
        nn
    } else {
        outward
    };
    Some(Spot {
        position,
        normal,
        across: n.reject_from_normalized(normal).normalize_or(b),
        up: (-b).reject_from_normalized(normal).normalize_or(n),
        occlusion: open(position, normal, r) * (0.75 + 0.25 * (1.0 - rho * rho * 0.5)),
        what: What::EndFace {
            rho,
            angle,
            radius: r,
            broken,
            seed: tube.seed,
            rot: if hollow {
                smoothstep(tube.hollow, tube.hollow * 0.8, rho)
            } else {
                0.0
            },
        },
    })
}

/// A fungus texel: on chart `part` ([`fungi::Part::ALL`]'s order). The
/// charts are shared, so it stands for every fungus at once.
fn fungus_spot(
    fungi: &[fungi::Fungus],
    layout: &Layout,
    part: usize,
    x: u32,
    y: u32,
) -> Option<Spot> {
    let chart = layout.fungi.as_ref()?.get(part)?;
    let first = fungi.first()?;
    let (s, t) = chart.point(x as f32 + 0.5, y as f32 + 0.5);
    let (dx, dy) = ((s - 0.5) / 0.48, (t - 0.5) / 0.48);
    let rho = (dx * dx + dy * dy).sqrt().min(1.2);
    let angle = dy.atan2(dx);
    Some(Spot {
        position: first.root,
        normal: Vec3::Y,
        across: Vec3::X,
        up: Vec3::Z,
        occlusion: 1.0,
        what: What::Fungus {
            part: fungi::Part::ALL[part],
            rho,
            angle,
            seed: first.seed,
        },
    })
}

pub(super) fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub(super) fn encode_color(linear: Vec3) -> [u8; 3] {
    linear
        .to_array()
        .map(|c| (to_srgb(c) * 255.0).round().clamp(0.0, 255.0) as u8)
}
