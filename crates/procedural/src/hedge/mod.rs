//! Clipped hedges (`.axhedge` recipes): a hedge filling a box, as a
//! gardener keeps one: flat faces with soft bulges where it grew back
//! unevenly, rounded along the top's edges, square where it meets the
//! ground. Its body is a shell over that shape (`shell`), drawn as the
//! dark leaves deep inside a hedge; over it stand small cut-out sprigs of
//! leaves (`sprigs`), each a cut shoot's tip, from atlases drawn by
//! `assets/hedges/textures/bake.py` (no photographs).
//!
//! The caller gives the box's size in units (its length along X, height
//! along Y, depth along Z, its foot's middle at the origin) and gets back
//! the hedge in pieces [`PIECE_SIZE`] long, each with its model's objects:
//! `Hedge` and its simpler `Hedge_LOD1` and `Hedge_LOD2` copies.
//!
//! Deterministic: the same recipe on the same box gives the same hedge
//! ([`HEDGE_GENERATOR_VERSION`] changes when the output does).

mod along;
mod maps;
mod shell;
mod sprigs;
#[cfg(test)]
mod tests;

pub use along::{PlacedPiece, along};
use axcenity_assets::{AlphaMode, ModelMaterial, Primitive};
use glam::Vec3;
pub use maps::{TEXTURES, Textured, textured};
use serde::{Deserialize, Serialize};

/// Bump when the same recipe on the same box would give a different hedge.
pub const HEDGE_GENERATOR_VERSION: u32 = 1;

/// The newest recipe format this engine reads.
pub const HEDGE_FORMAT: u32 = 1;

/// How long each piece of a hedge is, in units (3.5 m): a piece is drawn,
/// culled and simplified with distance on its own.
pub const PIECE_SIZE: f32 = 10.0;

/// Which hedge it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HedgeLook {
    /// Privet (Ligustrum ovalifolium): oval glossy leaves 3-5 cm long, mid
    /// green; the usual garden and street hedge.
    #[default]
    Privet,
    /// Box (Buxus sempervirens): small rounded leaves 1.5-2.5 cm, yellow-
    /// green new growth over darker; low edging and formal hedges.
    Boxwood,
    /// Yew (Taxus baccata): flat dark needles 2-3 cm; tall, dense, very
    /// dark formal hedges.
    Yew,
}

/// What each look is made of: its leaves' and sprigs' sizes and colours.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LookShape {
    /// A sprig card's length, in units, before its own variation.
    pub sprig: f32,
    /// Sprigs over each square unit of the hedge's face, in the full copy.
    pub density: f32,
    /// How far the bulges stand out, in units, on a hedge just clipped.
    pub bulge: f32,
    /// How wide the bulges are, in units.
    pub bulge_size: f32,
    /// The inside's tile, in units across.
    pub tile: f32,
    /// The share of the face that is hollows (near-black shade between
    /// clumps of leaves, as in a clipped privet), and how wide they are.
    pub hollows: f32,
    pub hollow_size: f32,
    /// How far off the surface a sprig rises, from its normal (radians):
    /// they lie along the face (a clipped face is flat), turned every way;
    /// box's stand up a little more, so its tiny leaves read as texture.
    pub lie: (f32, f32),
    /// How bright its sides are against its top (see [`side_material`]).
    pub side: f32,
    /// The share of the face left without sprigs in small gaps, and how
    /// big they are (units): the inside's dark pockets show there.
    pub gaps: f32,
    pub gap_size: f32,
}

impl HedgeLook {
    pub const ALL: [HedgeLook; 3] = [HedgeLook::Privet, HedgeLook::Boxwood, HedgeLook::Yew];

    pub fn name(self) -> &'static str {
        match self {
            HedgeLook::Privet => "Privet",
            HedgeLook::Boxwood => "Box",
            HedgeLook::Yew => "Yew",
        }
    }

    /// Its item of the `HedgeLook` enum (a Hedge's `Look`).
    pub fn item(self) -> &'static str {
        match self {
            HedgeLook::Privet => "Privet",
            HedgeLook::Boxwood => "Boxwood",
            HedgeLook::Yew => "Yew",
        }
    }

    /// The look an item of the `HedgeLook` enum names.
    pub fn from_item(item: &str) -> Option<HedgeLook> {
        HedgeLook::ALL.into_iter().find(|look| look.item() == item)
    }

    /// The file name stem of its maps in `assets/hedges/textures/`.
    fn file(self) -> &'static str {
        match self {
            HedgeLook::Privet => "privet",
            HedgeLook::Boxwood => "boxwood",
            HedgeLook::Yew => "yew",
        }
    }

    /// Its sprigs' material's name, which their maps are linked by.
    pub fn leaf_material(self) -> String {
        format!("{}HedgeLeaves", self.name())
    }

    /// Its inside's material's name.
    pub fn inside_material(self) -> String {
        format!("{}HedgeInside", self.name())
    }

    /// The inside's hollows: the same maps, darker.
    pub fn deep_material(self) -> String {
        format!("{}HedgeDeep", self.name())
    }

    /// The inside's sides: the same maps, in the top's shade.
    pub fn side_material(self) -> String {
        format!("{}HedgeSide", self.name())
    }

    /// Its simpler copies' one material, which is the inside and the sprigs
    /// together: one draw a copy.
    pub fn far_material(self) -> String {
        format!("{}HedgeFar", self.name())
    }

    /// The far material's atlas: the sprigs and the inside's top, sides
    /// and hollows (`shell::FAR_REGIONS`).
    pub fn far_maps(self) -> [String; 3] {
        let f = self.file();
        [
            format!("hedge_{f}_far.png"),
            format!("hedge_{f}_far_normal.jpg"),
            format!("hedge_{f}_far_orm.jpg"),
        ]
    }

    /// Its sprigs' maps (colour with cut-out alpha, normal, ORM) and its
    /// inside's, in `assets/hedges/textures/`.
    pub fn leaf_maps(self) -> [String; 3] {
        let f = self.file();
        [
            format!("hedge_{f}.png"),
            format!("hedge_{f}_normal.jpg"),
            format!("hedge_{f}_orm.jpg"),
        ]
    }

    pub fn inside_maps(self) -> [String; 3] {
        let f = self.file();
        [
            format!("hedge_{f}_inside.jpg"),
            format!("hedge_{f}_inside_normal.jpg"),
            format!("hedge_{f}_inside_orm.jpg"),
        ]
    }

    pub(crate) fn shape(self) -> LookShape {
        match self {
            // A privet sprig about 10 cm long: a clipped face is many
            // short tips, so it reads as fine even leaf, not feathers.
            HedgeLook::Privet => LookShape {
                sprig: 0.3,
                density: 34.0,
                bulge: 0.07,
                bulge_size: 1.4,
                // Twice the sprig: room for the tile's dark pockets
                // without them repeating in a row.
                tile: 0.84,
                hollows: 0.0,
                hollow_size: 0.36,
                lie: (1.15, 1.45),
                side: 0.8,
                gaps: 0.3,
                gap_size: 0.12,
            },
            // A box sprig about 5 cm; box is clipped tight, fine and even:
            // its face is the tile's leaves (1.5 to 2.5 cm), the sprigs few,
            // breaking up its outline.
            HedgeLook::Boxwood => LookShape {
                sprig: 0.15,
                density: 40.0,
                // Lumps about 15 cm, so the face isn't felt from afar;
                // shallow, or from 10 m they read as holes.
                bulge: 0.07,
                bulge_size: 0.45,
                tile: 0.4,
                hollows: 0.0,
                hollow_size: 0.3,
                lie: (0.85, 1.25),
                side: 0.72,
                gaps: 0.0,
                gap_size: 0.1,
            },
            // A yew shoot about 10 cm.
            HedgeLook::Yew => LookShape {
                sprig: 0.28,
                density: 36.0,
                bulge: 0.06,
                bulge_size: 1.6,
                tile: 0.4,
                hollows: 0.12,
                hollow_size: 0.4,
                lie: (1.15, 1.45),
                side: 0.92,
                gaps: 0.0,
                gap_size: 0.1,
            },
        }
    }
}

/// What to make.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HedgeRecipe {
    pub format: u32,
    pub look: HedgeLook,
    pub seed: u32,
    /// How long since it was clipped, 0 (just now: flat, tight) to 1 (a
    /// season's growth: lumpy, with shoots standing out).
    pub growth: f32,
    /// How round the top's edges are, 0 (sharp) to 1 (a half round top).
    pub round: f32,
}

impl Default for HedgeRecipe {
    fn default() -> Self {
        HedgeRecipe {
            format: HEDGE_FORMAT,
            look: HedgeLook::Privet,
            seed: 1,
            growth: 0.3,
            round: 0.12,
        }
    }
}

impl HedgeRecipe {
    pub fn from_json(text: &str) -> Result<HedgeRecipe, String> {
        let recipe: HedgeRecipe =
            serde_json::from_str(text).map_err(|error| format!("isn't a hedge recipe: {error}"))?;
        if recipe.format > HEDGE_FORMAT {
            return Err(format!(
                "was written by a newer engine (format {}, this one reads {HEDGE_FORMAT})",
                recipe.format
            ));
        }
        Ok(recipe)
    }

    pub fn to_json(&self) -> String {
        let mut value = serde_json::to_value(self).expect("a recipe is plain data");
        if let Some(fields) = value.as_object_mut() {
            fields.insert("generator".to_owned(), HEDGE_GENERATOR_VERSION.into());
        }
        serde_json::to_string_pretty(&value).expect("a recipe is plain data") + "\n"
    }
}

/// One copy's triangles of one material, in units; `colors` are the
/// renderer's packed foliage data (occlusion, sway, flutter, shade).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HedgeMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// The shell's triangles in a hollow, drawn darker
    /// ([`deep_material`]); a sprig mesh has none.
    pub deep: Vec<u32>,
    /// The shell's sides, under the top's light ([`side_material`]).
    pub sides: Vec<u32>,
}

impl HedgeMesh {
    pub fn triangles(&self) -> usize {
        (self.indices.len() + self.deep.len() + self.sides.len()) / 3
    }

    pub(crate) fn push(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], color: [f32; 4]) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.normalize_or(Vec3::Y).to_array());
        self.uvs.push(uv);
        self.colors.push(color);
        self.positions.len() as u32 - 1
    }
}

/// One piece of a hedge: its full copy, then the two simpler ones, each
/// as (inside, sprigs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HedgePiece {
    pub levels: Vec<(HedgeMesh, HedgeMesh)>,
    /// A topiary's bare stem, in every copy (`None` for a hedge).
    pub stem: Option<Stem>,
}

/// A topiary's bare stem: a round post from `from` to `to` (units, up
/// from the foot), `radius` thick, in [`stem_material`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub from: f32,
    pub to: f32,
    pub radius: f32,
}

/// A hedge, in pieces along its length.
pub struct Hedge {
    pub look: HedgeLook,
    pub pieces: Vec<HedgePiece>,
    /// How many sprigs the full copy has.
    pub sprigs: usize,
}

/// The copies' detail: the shell's grid step (units), the share of the
/// full copy's sprigs, and how much bigger each is.
const LEVELS: [(f32, f32, f32); 3] = [(0.2, 1.0, 1.0), (0.5, 0.3, 1.7), (1.1, 0.08, 3.2)];

/// Makes `recipe` filling a box `size` (its foot's middle at the origin),
/// cut into pieces [`PIECE_SIZE`] long.
pub fn generate(recipe: &HedgeRecipe, size: Vec3) -> Hedge {
    generate_in_pieces(recipe, size, PIECE_SIZE)
}

/// [`generate`] with pieces `piece` units long (`f32::INFINITY` for one).
pub fn generate_in_pieces(recipe: &HedgeRecipe, size: Vec3, piece: f32) -> Hedge {
    let size = size.max(Vec3::splat(0.2));
    let form = shell::Form::new(recipe, size);
    let count = if piece.is_finite() {
        (size.x / piece.max(1.0)).ceil().max(1.0) as usize
    } else {
        1
    };
    let along = size.x / count as f32;
    let mut pieces = Vec::with_capacity(count);
    let mut sprigs = 0;
    for k in 0..count {
        let x0 = -size.x / 2.0 + along * k as f32;
        let span = (x0, x0 + along, k == 0, k + 1 == count);
        let shell_span = overlapped(span, size.x);
        let levels: Vec<(HedgeMesh, HedgeMesh)> = LEVELS
            .iter()
            .enumerate()
            .map(|(level, &(step, share, grow))| {
                let inside = form.mesh(shell_span, step, level > 0);
                let leaves = sprigs::place(&form, recipe, span, level as u64, share, grow);
                (inside, leaves)
            })
            .collect();
        sprigs += levels[0].1.triangles() / 2;
        pieces.push(HedgePiece { levels, stem: None });
    }
    Hedge {
        look: recipe.look,
        pieces,
        sprigs,
    }
}

/// A topiary's sprigs against its look's hedge sprigs: as long, and as many.
const TOPIARY_SPRIG: f32 = 0.5;
const TOPIARY_DENSITY: f32 = 3.0;

/// A topiary shape: a single clipped plant cut to a form of its own,
/// in the look's leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Topiary {
    /// A ball filling its box (a box ball is as tall as it is wide).
    Ball,
    /// A cone standing on its foot.
    Cone,
    /// A cone with a groove wound round it `turns` times up a bare stem.
    Spiral { turns: f32 },
}

/// Makes `recipe`'s leaves cut to `shape`, filling a box `size` (its
/// foot's middle at the origin), as one piece. With `clear` above 0 the
/// head stands that high on a bare stem (a lollipop standard); a spiral
/// has a stem up its middle, showing in its groove.
pub fn topiary(recipe: &HedgeRecipe, shape: Topiary, size: Vec3, clear: f32) -> Hedge {
    let size = size.max(Vec3::splat(0.2));
    // A topiary is clipped tighter than a hedge and seen closer: no shoots
    // grown out (on a ball they stood out as spikes), no dark hollows (on a
    // cone they were black patches), and sprigs half as long, three times
    // as many, lying close, so its face is many small leaves with light
    // and dark between them (a few long ones on a smooth ball read as a
    // painted ball with leaves stuck on).
    let recipe = &HedgeRecipe {
        growth: 0.0,
        ..recipe.clone()
    };
    let mut form = shell::Form::new(recipe, size);
    form.shape.sprig *= TOPIARY_SPRIG;
    form.shape.density *= TOPIARY_DENSITY;
    form.shape.hollows = 0.0;
    form.shape.lie = (1.2, 1.45);
    form.solid = match shape {
        Topiary::Ball => shell::Solid::Ball,
        Topiary::Cone => shell::Solid::Cone,
        Topiary::Spiral { turns } => shell::Solid::Spiral { turns },
    };
    let clear = clear.max(0.0);
    let span = (-size.x / 2.0, size.x / 2.0, true, true);
    let levels: Vec<(HedgeMesh, HedgeMesh)> = LEVELS
        .iter()
        .enumerate()
        .map(|(level, &(step, share, grow))| {
            // A spiral's coils are narrower than the hedge grid: a finer one,
            // or the gaps between them come out jagged.
            let step = match shape {
                Topiary::Spiral { .. } => step * [0.5, 0.6, 0.55][level],
                _ => step,
            };
            let mut inside = form.mesh(span, step, level > 0);
            let mut leaves = sprigs::place(&form, recipe, span, level as u64, share, grow);
            for p in inside
                .positions
                .iter_mut()
                .chain(leaves.positions.iter_mut())
            {
                p[1] += clear;
            }
            (inside, leaves)
        })
        .collect();
    let thick = (size.x.min(size.z) * 0.045).clamp(0.05, 0.12);
    let stem = match shape {
        _ if clear > 0.0 => Some(Stem {
            from: 0.0,
            to: clear + size.y * 0.5,
            radius: thick,
        }),
        Topiary::Spiral { .. } => Some(Stem {
            from: 0.0,
            to: size.y * 0.9,
            radius: thick * 1.3,
        }),
        _ => None,
    };
    let sprigs = levels[0].1.triangles() / 2;
    Hedge {
        look: recipe.look,
        pieces: vec![HedgePiece { levels, stem }],
        sprigs,
    }
}

/// The bark of a topiary's stem: plain, a grey brown.
pub fn stem_material() -> ModelMaterial {
    ModelMaterial {
        name: "TopiaryStem".to_owned(),
        base_color: [0.16, 0.13, 0.1, 1.0],
        roughness: 0.92,
        ..ModelMaterial::default()
    }
}

impl Stem {
    /// The stem as a primitive, `sides` round, moved by `offset`.
    fn primitive(&self, sides: u32, offset: Vec3) -> Primitive {
        let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
        for k in 0..=sides {
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            let n = Vec3::new(a.cos(), 0.0, a.sin());
            // A little thinner at the top, as a trained stem is.
            for (y, r) in [(self.from, self.radius), (self.to, self.radius * 0.8)] {
                positions.push((n * r + Vec3::new(0.0, y, 0.0) + offset).to_array());
                normals.push(n.to_array());
                uvs.push([k as f32 / sides as f32, y]);
            }
        }
        for k in 0..sides {
            let v = k * 2;
            indices.extend([v, v + 1, v + 3, v, v + 3, v + 2]);
        }
        Primitive::new(positions, normals, uvs, indices, stem_material())
    }
}

/// How far a piece's shell reaches into the next one's, in units: two
/// pieces drawn at different copies (grids) would leave a crack between
/// them, dark or open to the sky.
const OVERLAP: f32 = 0.12;

/// `span` reaching [`OVERLAP`] further where it meets another piece (not
/// past the hedge's ends, `length` long about its middle).
pub(crate) fn overlapped(span: (f32, f32, bool, bool), length: f32) -> (f32, f32, bool, bool) {
    let (x0, x1, first, last) = span;
    let half = length / 2.0;
    (
        (x0 - OVERLAP).max(-half),
        (x1 + OVERLAP).min(half),
        first,
        last,
    )
}

impl HedgePiece {
    /// The triangles of copy `level`.
    pub fn triangles(&self, level: usize) -> usize {
        self.levels.get(level).map_or(0, |(inside, leaves)| {
            inside.triangles() + leaves.triangles()
        })
    }

    /// The box round the full copy, in units.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let (inside, leaves) = self.levels.first()?;
        let mut points = inside
            .positions
            .iter()
            .chain(&leaves.positions)
            .map(|&p| Vec3::from(p));
        let first = points.next()?;
        let stem = self.stem.iter().flat_map(|stem| {
            [
                Vec3::new(-stem.radius, stem.from, -stem.radius),
                Vec3::new(stem.radius, stem.to, stem.radius),
            ]
        });
        Some(
            points
                .chain(stem)
                .fold((first, first), |(low, high), p| (low.min(p), high.max(p))),
        )
    }

    /// The piece's model objects (`Hedge`, `Hedge_LOD1`, `Hedge_LOD2`),
    /// each with its inside and its sprigs, moved by `offset`.
    pub fn objects(&self, look: HedgeLook, offset: Vec3) -> Vec<(String, Vec<Primitive>)> {
        let materials = Textured {
            inside: inside_material(look),
            side: side_material(look),
            deep: deep_material(look),
            leaves: leaf_material(look),
            far: far_material(look),
        };
        self.objects_with(&materials, offset)
    }

    /// [`HedgePiece::objects`] drawn with `materials` (such as
    /// [`textured`]'s).
    pub fn objects_with(
        &self,
        materials: &Textured,
        offset: Vec3,
    ) -> Vec<(String, Vec<Primitive>)> {
        self.levels
            .iter()
            .enumerate()
            .map(|(index, level)| {
                let name = match index {
                    0 => "Hedge".to_owned(),
                    _ => format!("Hedge_LOD{index}"),
                };
                let mut primitives: Vec<Primitive> = if index == 0 {
                    level_primitives(level, materials, offset)
                } else {
                    far_primitive(level, &materials.far, offset)
                        .into_iter()
                        .collect()
                };
                if let Some(stem) = &self.stem {
                    primitives.push(stem.primitive([10, 6, 4][index.min(2)], offset));
                }
                (name, primitives)
            })
            .collect()
    }
}

/// A simpler copy's inside (already in the far atlas) and its sprigs as
/// one primitive, moved by `offset`.
fn far_primitive(
    (inside, leaves): &(HedgeMesh, HedgeMesh),
    material: &ModelMaterial,
    offset: Vec3,
) -> Option<Primitive> {
    let moved = |p: &[f32; 3]| (Vec3::from(*p) + offset).to_array();
    let positions: Vec<_> = inside
        .positions
        .iter()
        .chain(&leaves.positions)
        .map(moved)
        .collect();
    if positions.is_empty() {
        return None;
    }
    let normals = inside
        .normals
        .iter()
        .chain(&leaves.normals)
        .copied()
        .collect();
    let uvs = inside
        .uvs
        .iter()
        .copied()
        .chain(leaves.uvs.iter().map(|&uv| shell::far_sprig_uv(uv)))
        .collect();
    let first = inside.positions.len() as u32;
    let indices = inside
        .indices
        .iter()
        .chain(&inside.sides)
        .chain(&inside.deep)
        .copied()
        .chain(leaves.indices.iter().map(|k| k + first))
        .collect();
    Some(Primitive::new(
        positions,
        normals,
        uvs,
        indices,
        material.clone(),
    ))
}

/// One copy's inside, hollows and sprigs as primitives, moved by `offset`.
fn level_primitives(
    (inside_mesh, leaf_mesh): &(HedgeMesh, HedgeMesh),
    materials: &Textured,
    offset: Vec3,
) -> Vec<Primitive> {
    let primitive = |mesh: &HedgeMesh, indices: &[u32], material: &ModelMaterial| {
        let mut primitive = Primitive::new(
            mesh.positions
                .iter()
                .map(|&p| (Vec3::from(p) + offset).to_array())
                .collect(),
            mesh.normals.clone(),
            mesh.uvs.clone(),
            indices.to_vec(),
            material.clone(),
        );
        // Only a plant's packed data rides in the colours: the inside,
        // lit as a plain surface, would take them as its colour.
        if material.foliage_data {
            primitive.colors = mesh.colors.clone();
        }
        primitive
    };
    let mut primitives = Vec::new();
    if !inside_mesh.indices.is_empty() {
        primitives.push(primitive(
            inside_mesh,
            &inside_mesh.indices,
            &materials.inside,
        ));
    }
    if !inside_mesh.sides.is_empty() {
        primitives.push(primitive(inside_mesh, &inside_mesh.sides, &materials.side));
    }
    if !inside_mesh.deep.is_empty() {
        primitives.push(primitive(inside_mesh, &inside_mesh.deep, &materials.deep));
    }
    if !leaf_mesh.indices.is_empty() {
        primitives.push(primitive(leaf_mesh, &leaf_mesh.indices, &materials.leaves));
    }
    primitives
}

impl Hedge {
    /// The triangles of copy `level`, all pieces together.
    pub fn triangles(&self, level: usize) -> usize {
        self.pieces.iter().map(|piece| piece.triangles(level)).sum()
    }

    /// The box round the whole hedge, in units.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.pieces
            .iter()
            .filter_map(HedgePiece::bounds)
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
    }
}

/// The inside: the heap of leaves under the sprigs, solid (no light passes
/// a hedge), lit as a plain surface: as a leaf, the renderer's crown
/// lighting washed its tile grey. Snow settles on it as on a hedge.
pub fn inside_material(look: HedgeLook) -> ModelMaterial {
    ModelMaterial {
        name: look.inside_material(),
        base_color: [1.0, 1.0, 1.0, 1.0],
        roughness: 1.0,
        metalness: 0.0,
        ..ModelMaterial::default()
    }
}

/// How dark the hollows are against the rest of the inside.
const DEEP: f32 = 0.16;

/// The inside's hollows: the inside's maps, near black.
pub fn deep_material(look: HedgeLook) -> ModelMaterial {
    ModelMaterial {
        name: look.deep_material(),
        base_color: [DEEP, DEEP, DEEP, 1.0],
        ..inside_material(look)
    }
}

/// The inside's sides: the inside's maps, a little darker (the look's
/// `side`): less sky reaches them than the top.
pub fn side_material(look: HedgeLook) -> ModelMaterial {
    let side = look.shape().side;
    ModelMaterial {
        name: look.side_material(),
        base_color: [side, side, side, 1.0],
        ..inside_material(look)
    }
}

/// The simpler copies' one material: the far atlas, cut out (its sprigs;
/// its inside's tiles are solid), from both sides, lit as a plain surface,
/// as the inside is. Its tiles have the sides' and the hollows' shade in
/// them, so it's white.
pub fn far_material(look: HedgeLook) -> ModelMaterial {
    ModelMaterial {
        name: look.far_material(),
        alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
        double_sided: true,
        ..inside_material(look)
    }
}

/// The sprigs: cut out of the atlas, lit from both sides, a little light
/// through them, shivering in the wind; evergreen (privet keeps most of
/// its leaves in a mild winter, box and yew all of theirs).
pub fn leaf_material(look: HedgeLook) -> ModelMaterial {
    ModelMaterial {
        name: look.leaf_material(),
        alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
        base_color: [1.0, 1.0, 1.0, 1.0],
        roughness: 1.0,
        metalness: 0.0,
        double_sided: true,
        translucency: 0.25,
        flutter: 0.02,
        glossy_leaf: look == HedgeLook::Privet,
        foliage_data: true,
        evergreen: true,
        ..ModelMaterial::default()
    }
}
