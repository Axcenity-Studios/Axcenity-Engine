//! What covers a roof (PlanRoof `Covering`): asphalt shingles, clay
//! barrel tiles, concrete tiles, natural or synthetic slate, standing
//! seam or corrugated metal, cedar shakes, aged copper or gravel.
//!
//! A covering is drawn three ways at once, so a whole roof stays cheap:
//!
//! - **Its textures** on the roof's own slabs: one material file each
//!   ([`Covering::material_file`]), made by `assets/roofing/make.py`, laid
//!   by [`lay`] so the courses run level along each slope's eave and up the
//!   slope, starting at the eave, with no seam between the triangles a
//!   slope is cut into. One copy covers 8 units ([`TILE_SIZE`]) and holds
//!   whole courses ([`Covering::courses`]), so every pitch shows real
//!   sizes.
//! - **Pieces where the outline shows** ([`blocks`]), in one model a roof:
//!   the raised seams of standing seam and copper, the wavy ends of clay
//!   tiles and corrugated sheet along the eaves, lined up with the
//!   textures' tiles and corrugations.
//! - **Its own ridge and hip caps**: cap shingles or slates in steps,
//!   round clay or concrete ridge tiles, a cedar ridge, a bent metal cap,
//!   or a rolled one over corrugated sheet. Valley flashing and rake
//!   boards stay the roof's own (`roof_creases.rs`).
//!
//! `Plain` is the roof as it was: its `Material`, `MaterialVariant` and
//! `Color`, laid along the slopes too, so its pieces meet without seams. With a covering the material
//! file stands in for both, and `Color` tints it: every covering's
//! textures are grey, so the roof shows the colour picked
//! ([`Covering::color`] is each one's usual colour, which the editor sets
//! when you pick it). Its `Material` is the one the covering acts like
//! for weathering, rain and footsteps ([`Covering::acts_like`]).

use std::f32::consts::TAU;
use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::roofs::Roof;
use super::*;
use crate::building::{Swept, TILE_SIZE, lined_up_on};

/// Where a project keeps the coverings' material files and maps (the
/// editor writes them there the first time one is used).
pub const FOLDER: &str = "assets/materials/roofing";

/// Units in a metre.
const UNITS: f32 = 1.0 / 0.35;

/// What covers a PlanRoof.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Covering {
    /// Its own Material and MaterialVariant.
    Plain,
    AsphaltShingles,
    ClayTiles,
    ConcreteTiles,
    Slate,
    SyntheticSlate,
    StandingSeam,
    Corrugated,
    CedarShakes,
    Copper,
    Gravel,
}

/// How a covering's ridges and hips are capped.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cap {
    /// A bent strip lying on both slopes: `width` metres down each side,
    /// `thick` thick, in pieces `step` metres apart (0: one long piece).
    Saddle { width: f32, thick: f32, step: f32 },
    /// Round ridge tiles: `width` metres down each side, `rise` high at
    /// the crown, `step` metres apart (0: one long rolled cap).
    Barrel { width: f32, rise: f32, step: f32 },
}

/// What a covering adds along its eaves, matching its textures.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Eave {
    None,
    /// The S of clay barrel tiles.
    Barrel,
    /// The waves of corrugated sheet.
    Waves,
}

impl Covering {
    pub const ALL: [Covering; 11] = [
        Covering::Plain,
        Covering::AsphaltShingles,
        Covering::ClayTiles,
        Covering::ConcreteTiles,
        Covering::Slate,
        Covering::SyntheticSlate,
        Covering::StandingSeam,
        Covering::Corrugated,
        Covering::CedarShakes,
        Covering::Copper,
        Covering::Gravel,
    ];

    /// Its name, as `PlanRoofCovering` has it.
    pub fn name(self) -> &'static str {
        match self {
            Covering::Plain => "Plain",
            Covering::AsphaltShingles => "AsphaltShingles",
            Covering::ClayTiles => "ClayTiles",
            Covering::ConcreteTiles => "ConcreteTiles",
            Covering::Slate => "Slate",
            Covering::SyntheticSlate => "SyntheticSlate",
            Covering::StandingSeam => "StandingSeam",
            Covering::Corrugated => "Corrugated",
            Covering::CedarShakes => "CedarShakes",
            Covering::Copper => "Copper",
            Covering::Gravel => "Gravel",
        }
    }

    pub fn of(value: Option<&Value>) -> Covering {
        match value {
            Some(Value::EnumItem(item)) => Covering::ALL
                .into_iter()
                .find(|covering| covering.name() == item.item)
                .unwrap_or(Covering::Plain),
            _ => Covering::Plain,
        }
    }

    /// The stem of its maps in `assets/roofing/` (and in [`FOLDER`]):
    /// `<stem>_color.jpg`, `_normal.jpg`, `_rough_ao.jpg`. None for Plain.
    pub fn stem(self) -> Option<&'static str> {
        Some(match self {
            Covering::Plain => return None,
            Covering::AsphaltShingles => "asphalt_shingles",
            Covering::ClayTiles => "clay_tiles",
            Covering::ConcreteTiles => "concrete_tiles",
            Covering::Slate => "slate",
            Covering::SyntheticSlate => "synthetic_slate",
            Covering::StandingSeam => "standing_seam",
            Covering::Corrugated => "corrugated",
            Covering::CedarShakes => "cedar_shakes",
            Covering::Copper => "copper",
            Covering::Gravel => "gravel",
        })
    }

    /// Its material file's path in a project. None for Plain.
    pub fn material_file(self) -> Option<String> {
        self.stem()
            .map(|_| format!("{FOLDER}/{}.material.json", self.name()))
    }

    /// The built-in material it acts like (weathering, rain, footsteps,
    /// and how it looks before its file is in the project).
    pub fn acts_like(self) -> Material {
        match self {
            Covering::Plain | Covering::Slate | Covering::SyntheticSlate => Material::Slate,
            Covering::AsphaltShingles => Material::Slate,
            Covering::ClayTiles => Material::Brick,
            Covering::ConcreteTiles => Material::Concrete,
            Covering::StandingSeam | Covering::Corrugated | Covering::Copper => Material::Metal,
            Covering::CedarShakes => Material::Wood,
            Covering::Gravel => Material::Granite,
        }
    }

    /// Its usual colour (sRGB), which the editor sets when it's picked.
    pub fn color(self) -> Color3 {
        let (r, g, b) = match self {
            Covering::Plain => (0.32, 0.3, 0.32),
            Covering::AsphaltShingles => (0.27, 0.27, 0.29),
            Covering::ClayTiles => (0.74, 0.38, 0.23),
            Covering::ConcreteTiles => (0.45, 0.44, 0.42),
            Covering::Slate => (0.3, 0.33, 0.37),
            Covering::SyntheticSlate => (0.27, 0.29, 0.32),
            Covering::StandingSeam => (0.25, 0.27, 0.29),
            Covering::Corrugated => (0.72, 0.74, 0.76),
            Covering::CedarShakes => (0.58, 0.43, 0.3),
            Covering::Copper => (0.42, 0.6, 0.52),
            Covering::Gravel => (0.6, 0.59, 0.56),
        };
        Color3::new(r, g, b)
    }

    /// Whether it's metal (its material file has metalness).
    pub fn metal(self) -> bool {
        matches!(
            self,
            Covering::StandingSeam | Covering::Corrugated | Covering::Copper
        )
    }

    /// How many courses run up one copy of its textures (0: no courses),
    /// as `assets/roofing/make.py`'s LAYOUT has them.
    pub fn courses(self) -> u32 {
        match self {
            Covering::AsphaltShingles => 20,
            Covering::ClayTiles | Covering::ConcreteTiles => 8,
            Covering::Slate => 13,
            Covering::SyntheticSlate => 12,
            Covering::CedarShakes => 11,
            _ => 0,
        }
    }

    /// How many tiles, pans or corrugations run across one copy (0: they
    /// vary), as LAYOUT has them.
    pub fn columns(self) -> u32 {
        match self {
            Covering::AsphaltShingles => 3,
            Covering::ClayTiles => 10,
            Covering::ConcreteTiles => 9,
            Covering::Slate => 11,
            Covering::SyntheticSlate => 9,
            Covering::StandingSeam => 7,
            Covering::Corrugated => 36,
            Covering::Copper => 8,
            _ => 0,
        }
    }

    fn cap(self) -> Option<Cap> {
        Some(match self {
            Covering::Plain | Covering::Gravel => return None,
            Covering::AsphaltShingles => Cap::Saddle {
                width: 0.15,
                thick: 0.008,
                step: 0.14,
            },
            // Angled slate ridge pieces thick enough to read along the
            // ridge, not only down a hip (1.2 cm vanished into the slates).
            Covering::Slate | Covering::SyntheticSlate => Cap::Saddle {
                width: 0.18,
                thick: 0.03,
                step: 0.3,
            },
            Covering::CedarShakes => Cap::Saddle {
                width: 0.15,
                thick: 0.022,
                step: 0.2,
            },
            Covering::StandingSeam | Covering::Copper => Cap::Saddle {
                width: 0.2,
                thick: 0.03,
                step: 0.0,
            },
            Covering::ClayTiles => Cap::Barrel {
                width: 0.13,
                rise: 0.13,
                step: 0.35,
            },
            Covering::ConcreteTiles => Cap::Barrel {
                width: 0.16,
                rise: 0.1,
                step: 0.38,
            },
            Covering::Corrugated => Cap::Barrel {
                width: 0.2,
                rise: 0.07,
                step: 0.0,
            },
        })
    }

    fn eave(self) -> Eave {
        match self {
            Covering::ClayTiles => Eave::Barrel,
            Covering::Corrugated => Eave::Waves,
            _ => Eave::None,
        }
    }

    /// The raised seams' (width, height) in metres, if it has them.
    fn seams(self) -> Option<(f32, f32)> {
        match self {
            Covering::StandingSeam => Some((0.025, 0.04)),
            Covering::Copper => Some((0.02, 0.03)),
            _ => None,
        }
    }

    /// How high (units) its raised seams stand over the roof's top: 0 for
    /// a covering without any.
    pub(super) fn seam_height(self) -> f32 {
        self.seams().map_or(0.0, |(_, height)| height * UNITS)
    }

    /// Whether it has ridge and hip caps of its own, in place of the
    /// roof's plain `RidgeCap`.
    pub fn caps_ridges(self) -> bool {
        self.cap().is_some()
    }

    /// Its own ridge caps' size in units, if it has them: how far they
    /// reach down each slope and how thick (or, round, how high) they are.
    pub fn ridge_cap_size(self) -> Option<(f32, f32)> {
        self.cap().map(|cap| match cap {
            Cap::Saddle { width, thick, .. } => (width * UNITS, thick * UNITS),
            Cap::Barrel { width, rise, .. } => (width * UNITS, rise * UNITS),
        })
    }

    /// The paths (in a project) of its three maps: colour, normal, and
    /// roughness/occlusion/metalness packed. None for Plain.
    pub fn maps(self) -> Option<[String; 3]> {
        let stem = self.stem()?;
        Some(["color", "normal", "rough_ao"].map(|kind| format!("{FOLDER}/{stem}_{kind}.jpg")))
    }
}

/// How `roof` looks: its covering's material file, tinted by its Color
/// and acting like [`Covering::acts_like`], or (Plain) its own Material and
/// MaterialVariant.
pub fn look(roof: &Roof) -> Look {
    match roof.covering.material_file() {
        Some(file) => part(roof.covering.acts_like(), roof.color, 0.0).with_variant(Some(&file)),
        None => part(roof.material, roof.color, 0.0).with_variant(roof.variant.as_deref()),
    }
}

/// A slope's texture frame: U along its eave, V up it, from where its
/// courses start (its eave line, less how far up it already is).
#[derive(Clone, Copy, Debug)]
struct Frame {
    origin: Vec3,
    u: Vec3,
    v: Vec3,
    n: Vec3,
}

impl Frame {
    fn of(face: &RoofFace) -> Frame {
        if face.kind == FaceKind::Flat || face.up_slope.length_squared() < 1e-6 {
            // A flat roof: as the ground has it.
            return Frame {
                origin: Vec3::ZERO,
                u: Vec3::X,
                v: Vec3::NEG_Z,
                n: Vec3::Y,
            };
        }
        // Square to its corners, and straight up the slope in its plane.
        let n = face_normal(face);
        let v = (Vec3::Y - n * n.y).normalize();
        let u = v.cross(n).normalize();
        Frame {
            origin: face.eave[0] - v * face.climbed,
            u,
            v,
            n,
        }
    }

    /// `p`'s (U, V) in units.
    fn at(&self, p: Vec3) -> Vec2 {
        let d = p - self.origin;
        Vec2::new(d.dot(self.u), d.dot(self.v))
    }

    /// The point (U, V) in units, `up` units off the slope.
    fn point(&self, uv: Vec2, up: f32) -> Vec3 {
        self.origin + self.u * uv.x + self.v * uv.y + self.n * up
    }

    /// Texture coordinates of `p`, as the slope's own textures have them:
    /// V runs down the picture, so down the slope (the picture's top is up
    /// the slope).
    fn uv(&self, p: Vec3) -> Vec2 {
        let at = self.at(p);
        Vec2::new(at.x, -at.y) / TILE_SIZE
    }
}

/// `block` (one of `face`'s "Roof" pieces) with its textures laid along
/// the slope: courses level along the eave, the first starting on it, the
/// same frame for every piece of the face, so they meet without seams.
pub fn lay(block: &Block, face: &RoofFace) -> Block {
    let frame = Frame::of(face);
    // The texture's V runs down the slope ([`Frame::uv`]).
    lined_up_on(block, frame.origin, frame.u, -frame.v)
}

/// `face`'s upward normal, from its corners (its own when they're in a
/// line).
fn face_normal(face: &RoofFace) -> Vec3 {
    let [a, b, c] = face.corners;
    let n = (b - a).cross(c - a).normalize_or_zero();
    let n = if n == Vec3::ZERO {
        face.normal.normalize_or_zero()
    } else {
        n
    };
    if n.y < 0.0 { -n } else { n }
}

/// Lays every "Roof" slab of `out` along the face it lies on ([`lay`]):
/// the nearest one in its plane, a slab `thickness` thick (a face may sit
/// a little off the slab's top where a roof's bands meet).
pub fn lay_all(out: &mut [Block], faces: &[RoofFace], thickness: f32) {
    for block in out.iter_mut().filter(|block| block.name == "Roof") {
        // A slab mitred where slopes meet is a model (`roof_slabs.rs`):
        // its corners take the slope's textures as the cover's pieces do.
        if let Some((normal, _)) = super::roof_slabs::model_slab(block) {
            let face = faces
                .iter()
                .filter(|face| {
                    face.kind != FaceKind::GableEnd && normal.dot(face_normal(face)) > 0.999
                })
                .map(|face| {
                    (
                        (block.center - face.corners[0])
                            .dot(face_normal(face))
                            .abs(),
                        face,
                    )
                })
                .filter(|(off, _)| *off < thickness + 1.0)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let (Some((_, face)), Look::Swept(swept)) = (face, &mut block.look) {
                let frame = Frame::of(face);
                let swept = Arc::make_mut(swept);
                let (center, rotation) = (block.center, block.rotation);
                for (uv, p) in swept.body.uvs.iter_mut().zip(&swept.body.positions) {
                    *uv = frame.uv(center + rotation * Vec3::from(*p)).to_array();
                }
            }
            continue;
        }
        // A wedge pair's thin side is its X.
        let across = block.rotation * Vec3::X;
        let face = faces
            .iter()
            .filter(|face| {
                face.kind != FaceKind::GableEnd && across.dot(face_normal(face)).abs() > 0.999
            })
            .map(|face| {
                let off = (block.center - face.corners[0]).dot(face_normal(face));
                (off.abs(), face)
            })
            .filter(|(off, _)| *off < thickness + 1.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, face)) = face {
            *block = lay(block, face);
        }
    }
}

/// `block` (a slab on a slope of its own, such as a porch roof's) with its
/// textures laid as [`lay`] lays a roof's: from the eave line through
/// `eave`, up `up_slope`.
pub fn lay_from_eave(block: &Block, eave: Vec3, up_slope: Vec3) -> Block {
    let v = up_slope.normalize_or_zero();
    let n = (Vec3::Y - v * v.y).normalize_or_zero();
    if v == Vec3::ZERO || n == Vec3::ZERO {
        return block.clone();
    }
    lined_up_on(block, eave, v.cross(n), -v)
}

/// A model being built, in plan space; its texture coordinates from the
/// slope frames, so it shows the same textures as the slabs it lies on.
#[derive(Default)]
struct Pieces {
    body: Body,
}

impl Pieces {
    fn vertex(&mut self, p: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        self.body.positions.push(p.into());
        self.body.normals.push(normal.into());
        self.body.uvs.push(uv.into());
        (self.body.positions.len() - 1) as u32
    }

    /// The triangle `a`, `b`, `c` (anticlockwise seen from outside), flat
    /// shaded.
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], uv: &dyn Fn(Vec3) -> Vec2) {
        let normal = (b - a).cross(c - a);
        if normal.length_squared() < 1e-12 {
            return;
        }
        let normal = normal.normalize();
        let ids = [a, b, c].map(|p| self.vertex(p, normal, uv(p)));
        self.body.indices.extend(ids);
    }

    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], uv: &dyn Fn(Vec3) -> Vec2) {
        self.triangle([a, b, c], uv);
        self.triangle([a, c, d], uv);
    }

    /// A strip between the rows `low` and `high` (the same length), its
    /// outside facing `outward`, smooth across the rows.
    fn strip(&mut self, low: &[Vec3], high: &[Vec3], outward: Vec3, uv: &dyn Fn(Vec3) -> Vec2) {
        for i in 0..low.len().min(high.len()).saturating_sub(1) {
            let quad = [low[i], low[i + 1], high[i + 1], high[i]];
            let normal = (quad[1] - quad[0]).cross(quad[3] - quad[0]);
            if normal.dot(outward) >= 0.0 {
                self.quad(quad, uv);
            } else {
                self.quad([quad[0], quad[3], quad[2], quad[1]], uv);
            }
        }
    }

    /// A smooth sheet through the rows `rows` (each the same length),
    /// facing `outward`: normals from its neighbours, so a barrel looks
    /// round.
    fn sheet(&mut self, rows: &[Vec<Vec3>], outward: Vec3, uv: &dyn Fn(Vec3) -> Vec2) {
        let (n, m) = (rows.len(), rows.first().map_or(0, Vec::len));
        if n < 2 || m < 2 {
            return;
        }
        let at = |i: usize, j: usize| rows[i.min(n - 1)][j.min(m - 1)];
        let mut ids = vec![vec![0u32; m]; n];
        for i in 0..n {
            for j in 0..m {
                let across = at(i, j + 1) - at(i, j.saturating_sub(1));
                let along = at(i + 1, j) - at(i.saturating_sub(1), j);
                let mut normal = along.cross(across).normalize_or_zero();
                if normal.dot(outward) < 0.0 {
                    normal = -normal;
                }
                ids[i][j] = self.vertex(rows[i][j], normal, uv(rows[i][j]));
            }
        }
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                let (a, b, c, d) = (ids[i][j], ids[i + 1][j], ids[i + 1][j + 1], ids[i][j + 1]);
                let p = |k: u32| Vec3::from(self.body.positions[k as usize]);
                let facing = (p(b) - p(a)).cross(p(d) - p(a)).dot(outward) >= 0.0;
                if facing {
                    self.body.indices.extend([a, b, c, a, c, d]);
                } else {
                    self.body.indices.extend([a, c, b, a, d, c]);
                }
            }
        }
    }

    /// The pieces as one block drawn with `look` (the roof's own).
    fn block(mut self, look: &Look) -> Option<Block> {
        let Look::Part {
            material,
            color,
            variant,
            ..
        } = look
        else {
            return None;
        };
        if self.body.indices.is_empty() {
            return None;
        }
        let (low, high) = self.body.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &p| (low.min(p.into()), high.max(p.into())),
        );
        let center = (low + high) / 2.0;
        for p in &mut self.body.positions {
            *p = (Vec3::from(*p) - center).into();
        }
        Some(Block {
            name: "Covering",
            center,
            rotation: Quat::IDENTITY,
            size: (high - low).max(Vec3::splat(0.01)),
            look: Look::Swept(Arc::new(Swept {
                body: self.body,
                path: vec![low - center, high - center],
                closed: false,
                material: *material,
                color: *color,
                variant: variant.clone(),
                transparency: 0.0,
                wire: None,
                dull: false,
            })),
        })
    }
}

/// The pieces of `roof`'s covering over one outline whose slopes are
/// `faces` and whose creases are `lines`: raised seams, the eaves' wavy
/// ends and the ridge and hip caps, as one model (none for Plain).
pub fn blocks(plan: &Plan, roof: &Roof, faces: &[RoofFace], lines: &[RoofLine]) -> Vec<Block> {
    let _ = plan;
    let covering = roof.covering;
    if covering == Covering::Plain {
        return Vec::new();
    }
    let mut pieces = Pieces::default();
    let slopes: Vec<&RoofFace> = faces.iter().filter(|f| f.kind == FaceKind::Slope).collect();
    if let Some((width, height)) = covering.seams() {
        seams(
            &mut pieces,
            &slopes,
            covering,
            width * UNITS,
            height * UNITS,
        );
    }
    match covering.eave() {
        Eave::None => {}
        eave => eaves(&mut pieces, &slopes, covering, eave),
    }
    // The caps in the covering's own look, or as chosen for them
    // (`roof_trim.rs`), then one model of their own.
    let chosen = roof.trim.get(super::roof_trim::TrimPart::RidgeCaps);
    let mut caps = Pieces::default();
    if roof.ridge_caps
        && let Some(cap) = covering.cap()
    {
        let into = if chosen.is_some() {
            &mut caps
        } else {
            &mut pieces
        };
        for line in &straight_runs(lines) {
            ridge_cap(into, &slopes, lines, line, cap);
        }
    }
    let mut out: Vec<Block> = pieces.block(&look(roof)).into_iter().collect();
    if let Some(chosen) = chosen {
        out.extend(caps.block(&chosen.look()));
    }
    out
}

/// The ridges, hips and breaks in pitch (a gambrel's knee, a mansard's
/// top edge, capped as a ridge is rather than with a bare metal curb) of
/// `lines`, each joined to any that carries it on
/// in a straight line (a hip on down over the eaves to their corner), so
/// one cap runs the whole way without a joint.
fn straight_runs(lines: &[RoofLine]) -> Vec<RoofLine> {
    let mut out: Vec<RoofLine> = lines
        .iter()
        .filter(|l| matches!(l.kind, LineKind::Ridge | LineKind::Hip | LineKind::Break))
        .copied()
        .collect();
    let straight = |a: &RoofLine, b: &RoofLine| -> Option<RoofLine> {
        let (da, db) = (
            (a.b - a.a).normalize_or_zero(),
            (b.b - b.a).normalize_or_zero(),
        );
        if da.cross(db).length() > 1e-3 {
            return None;
        }
        // The two far ends, if they share a near one.
        for (p, q) in [(a.a, a.b), (a.b, a.a)] {
            for (r, t) in [(b.a, b.b), (b.b, b.a)] {
                if p.distance(r) < 0.01 {
                    return Some(RoofLine {
                        a: q,
                        b: t,
                        kind: a.kind,
                    });
                }
            }
        }
        None
    };
    let mut joined = true;
    while joined {
        joined = false;
        'search: for i in 0..out.len() {
            for k in i + 1..out.len() {
                if let Some(line) = straight(&out[i], &out[k]) {
                    out[i] = line;
                    out.remove(k);
                    joined = true;
                    break 'search;
                }
            }
        }
    }
    out
}

/// `face`'s corners in its frame.
fn corners_in(frame: &Frame, face: &RoofFace) -> [Vec2; 3] {
    face.corners.map(|p| frame.at(p))
}

/// Where the line U = `u` crosses the triangle `t` (in a frame): its
/// lowest and highest V, if it does.
fn crossing(t: &[Vec2; 3], u: f32) -> Option<(f32, f32)> {
    let mut vs = Vec::new();
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        if (a.x - u) * (b.x - u) > 0.0 || (a.x - b.x).abs() < 1e-6 {
            if (a.x - u).abs() < 1e-6 {
                vs.push(a.y);
            }
            continue;
        }
        let s = (u - a.x) / (b.x - a.x);
        vs.push(a.y + (b.y - a.y) * s);
    }
    let low = vs.iter().copied().fold(f32::MAX, f32::min);
    let high = vs.iter().copied().fold(f32::MIN, f32::max);
    (high - low > 1e-3).then_some((low, high))
}

/// A raised seam up each pan edge of every slope (standing seam, copper),
/// `width` by `height` units, on the same lines as the textures' seams.
fn seams(pieces: &mut Pieces, slopes: &[&RoofFace], covering: Covering, width: f32, height: f32) {
    let spacing = TILE_SIZE / covering.columns().max(1) as f32;
    for face in slopes {
        let frame = Frame::of(face);
        let t = corners_in(&frame, face);
        let (low, high) = t.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.x), hi.max(p.x))
        });
        let uv = |p: Vec3| frame.uv(p);
        let mut k = (low / spacing).ceil() as i32;
        while (k as f32) * spacing <= high {
            let c = k as f32 * spacing;
            k += 1;
            let Some((v0, v1)) = crossing(&t, c) else {
                continue;
            };
            let half = width / 2.0;
            let at = |du: f32, v: f32, up: f32| frame.point(Vec2::new(c + du, v), up);
            let (l0, l1, r0, r1) = (
                at(-half, v0, 0.0),
                at(-half, v1, 0.0),
                at(half, v0, 0.0),
                at(half, v1, 0.0),
            );
            let (tl0, tl1, tr0, tr1) = (
                at(-half * 0.6, v0, height),
                at(-half * 0.6, v1, height),
                at(half * 0.6, v0, height),
                at(half * 0.6, v1, height),
            );
            // Sides, top and the two ends.
            pieces.quad([l0, l1, tl1, tl0], &uv);
            pieces.quad([r1, r0, tr0, tr1], &uv);
            pieces.quad([tl0, tl1, tr1, tr0], &uv);
            pieces.quad([l0, tl0, tr0, r0], &uv);
            pieces.quad([r1, tr1, tl1, l1], &uv);
        }
    }
}

/// How high (metres) a covering's eave profile stands at `x` metres
/// across its textures (as `make.py` draws them), 0 at its lowest.
fn eave_height(covering: Covering, x: f32) -> f32 {
    let pitch = TILE_SIZE / UNITS / covering.columns().max(1) as f32;
    let s = (x / pitch).rem_euclid(1.0);
    match covering.eave() {
        Eave::Barrel => {
            let profile = (0.5 + 0.5 * (TAU * (s - 0.25)).cos()).max(0.0).powf(0.75);
            0.07 * profile + 0.012
        }
        Eave::Waves => 0.017 / 2.0 * (1.0 + (TAU * s).cos()),
        Eave::None => 0.0,
    }
}

/// The wavy ends along each slope's eave edge (clay barrel tiles,
/// corrugated sheet): an end face from the slab up to the profile, and the
/// profile running back up the slope into the slab.
fn eaves(pieces: &mut Pieces, slopes: &[&RoofFace], covering: Covering, eave: Eave) {
    // The slopes' eave edges: per slope (edge), its lowest V and the U
    // its corners there reach.
    let mut edges: Vec<(usize, Frame, f32, f32, f32)> = Vec::new();
    for face in slopes {
        let frame = Frame::of(face);
        let t = corners_in(&frame, face);
        let lowest = t.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let (lo, hi) = t
            .iter()
            .filter(|p| (p.y - lowest).abs() < 0.01)
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p.x), hi.max(p.x))
            });
        match edges.iter_mut().find(|e| e.0 == face.edge) {
            Some(e) => {
                if lowest < e.2 - 0.01 {
                    *e = (face.edge, frame, lowest, lo, hi);
                } else if (lowest - e.2).abs() < 0.01 {
                    e.3 = e.3.min(lo);
                    e.4 = e.4.max(hi);
                }
            }
            None => edges.push((face.edge, frame, lowest, lo, hi)),
        }
    }
    // How far up the slope the profile runs into the slab, in units.
    let back = match eave {
        Eave::Barrel => 0.12 * UNITS,
        _ => 0.08 * UNITS,
    };
    let columns = covering.columns().max(1) as f32;
    let step = TILE_SIZE / columns / 12.0;
    for (_, frame, v, lo, hi) in edges {
        if hi - lo < 0.05 {
            continue;
        }
        let count = ((hi - lo) / step).ceil().max(1.0) as usize;
        let us: Vec<f32> = (0..=count)
            .map(|i| lo + (hi - lo) * i as f32 / count as f32)
            .collect();
        let up = |u: f32| eave_height(covering, u / UNITS) * UNITS;
        let foot: Vec<Vec3> = us
            .iter()
            .map(|&u| frame.point(Vec2::new(u, v), 0.0))
            .collect();
        let edge: Vec<Vec3> = us
            .iter()
            .map(|&u| frame.point(Vec2::new(u, v), up(u)))
            .collect();
        let mid: Vec<Vec3> = us
            .iter()
            .map(|&u| frame.point(Vec2::new(u, v + back * 0.5), up(u) * 0.75))
            .collect();
        let end: Vec<Vec3> = us
            .iter()
            .map(|&u| frame.point(Vec2::new(u, v + back), 0.0))
            .collect();
        let uv = |p: Vec3| frame.uv(p);
        // The end face looks down the slope, out from the eave.
        pieces.strip(&foot, &edge, -frame.v, &uv);
        pieces.sheet(&[edge, mid, end], frame.n, &uv);
    }
}

/// The two slopes meeting along `line`, and each one's direction away from
/// it down the slope (square to the line, in the slope).
fn sides(slopes: &[&RoofFace], line: &RoofLine) -> Option<[(Vec3, Vec3); 2]> {
    let along = (line.b - line.a).normalize_or_zero();
    let middle = (line.a + line.b) / 2.0;
    let mut found: Vec<(Vec3, Vec3)> = Vec::new();
    for face in slopes {
        let n = face_normal(face);
        let on = |p: Vec3| (p - face.corners[0]).dot(n).abs() < 0.02;
        if !(on(line.a) && on(line.b)) {
            continue;
        }
        // The line must be one of its edges.
        let edge = (0..3).any(|k| {
            let (p, q) = (face.corners[k], face.corners[(k + 1) % 3]);
            let d = (q - p).normalize_or_zero();
            d.cross(along).length() < 0.01 && (middle - p).cross(d).length() < 0.02
        });
        if !edge || found.iter().any(|(m, _)| m.dot(n) > 0.999) {
            continue;
        }
        let centre = (face.corners[0] + face.corners[1] + face.corners[2]) / 3.0;
        let mut away = n.cross(along).normalize_or_zero();
        if away.dot(centre - middle) < 0.0 {
            away = -away;
        }
        found.push((n, away));
    }
    (found.len() == 2).then(|| [found[0], found[1]])
}

/// One cap along a ridge or hip `line` of the roof whose lines are
/// `lines`: its section tucked into both slopes by a skirt, its sides
/// turned up enough for snow to lie on it as on the slopes, and a hip's
/// foot trimmed along the eaves it comes down between.
fn ridge_cap(
    pieces: &mut Pieces,
    slopes: &[&RoofFace],
    lines: &[RoofLine],
    line: &RoofLine,
    cap: Cap,
) {
    let Some([(na, da), (nb, db)]) = sides(slopes, line) else {
        return;
    };
    // Laid from the low end up (a hip's butts face down it).
    let (start, end) = if line.a.y <= line.b.y {
        (line.a, line.b)
    } else {
        (line.b, line.a)
    };
    let length = start.distance(end);
    if length < 0.05 {
        return;
    }
    let along = (end - start) / length;
    let up = (na + nb).normalize_or_zero();
    let width = match cap {
        Cap::Saddle { width, .. } | Cap::Barrel { width, .. } => width * UNITS,
    };
    // Where it meets another ridge or hip it stops there, its end closed
    // (running on past the meeting stood it up off the slopes beyond, over
    // a hip roof's peak or past a ridge's end over the hip below it).
    // Where a hip comes down to the eaves' corner, each side of it is cut
    // back along the eave beside it, as a hip shingle is trimmed to the
    // drip edge, rather than hanging out past it (a saltbox's skewed hip
    // has its steep side out over the long eave). Each eave there, as a
    // point on it and the way out of the roof, on the plan.
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let up_hip = flat(along).normalize_or_zero();
    let eaves_at_foot: Vec<(Vec2, Vec2)> = lines
        .iter()
        .filter(|l| l.kind == LineKind::Eave)
        .filter(|l| l.a.distance(start) < 0.02 || l.b.distance(start) < 0.02)
        .map(|l| {
            let n = flat(l.b - l.a).normalize_or_zero().perp();
            (flat(start), if n.dot(up_hip) > 0.0 { -n } else { n })
        })
        .collect();
    let trimmed = |p: Vec3| -> Vec3 {
        let back = eaves_at_foot
            .iter()
            .filter_map(|&(on, out)| {
                let past = (flat(p) - on).dot(out);
                let climb = -flat(along).dot(out);
                (past > 0.0 && climb > 1e-4).then_some(past / climb)
            })
            .fold(0.0, f32::max);
        p + along * back
    };
    // Its cross-section: points round from side A to side B, each with how
    // far off the slopes it stands at the butt of a piece.
    let section: Vec<Vec3> = match cap {
        Cap::Saddle { thick, .. } => {
            let (w, t) = (width, thick * UNITS);
            // Raised so its middle clears the crease.
            let crown = up * t / up.dot(na).max(0.2);
            vec![da * w, da * w + na * t, crown, db * w + nb * t, db * w]
        }
        Cap::Barrel { rise, .. } => {
            let (w, h) = (width, rise * UNITS);
            let (ea, eb) = (da * w, db * w);
            let peak = up * h;
            let control = peak * 2.0 - (ea + eb) / 2.0;
            (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    ea * (1.0 - t) * (1.0 - t) + control * 2.0 * t * (1.0 - t) + eb * t * t
                })
                .collect()
        }
    };
    // Each side's skirt: from the cap's edge down into the slope, so its
    // edge never stands off the tiles with light under it.
    let skirt = SKIRT * UNITS;
    let tucked = |p: Vec3, n: Vec3| trimmed(p - n * skirt);
    let step = match cap {
        Cap::Saddle { step, .. } | Cap::Barrel { step, .. } => step * UNITS,
    };
    // The pieces along the line: each starts at its butt, overlapping the
    // one before by a third, its butt standing a little proud.
    let pieces_along: Vec<(f32, f32)> = if step <= 0.0 {
        vec![(0.0, length)]
    } else {
        let count = (length / step).ceil().max(1.0) as usize;
        (0..count)
            .map(|i| {
                let s = i as f32 * step;
                (s, (s + step * 1.35).min(length))
            })
            .collect()
    };
    let uv_of = |p: Vec3| {
        let d = p - start;
        Vec2::new(d.dot(along), d.dot(up.cross(along))) / TILE_SIZE
    };
    // Round ridge tiles are bedded a little into the slopes (in mortar, or
    // over the sheet's crests), so their steep foot is under the snow;
    // a saddle lies on them.
    let lift = match cap {
        Cap::Saddle { .. } => 0.004 * UNITS,
        Cap::Barrel { .. } => -BEDDED * UNITS,
    };
    for (s0, s1) in pieces_along {
        // A piece's butt flares out a touch over the one below it.
        let flare = if step > 0.0 { 1.06 } else { 1.0 };
        let row = |s: f32, scale: f32| -> Vec<Vec3> {
            section
                .iter()
                .map(|&p| trimmed(start + along * s + p * scale + up * lift))
                .collect()
        };
        let tail = row(s1, 1.0);
        // Trimmed at a hip's foot, a point of the (flared) butt can be
        // cut back further up the hip than the tail beside it: held at
        // the tail there, so the piece never folds over on itself.
        let butt: Vec<Vec3> = row(s0, flare)
            .into_iter()
            .zip(&tail)
            .map(|(b, &t)| if (b - t).dot(along) > 0.0 { t } else { b })
            .collect();
        let first = pieces.body.positions.len();
        pieces.sheet(&[butt.clone(), tail.clone()], up, &uv_of);
        // No more than the slopes beside it do: snow slides off a steep
        // mansard's hips as off its slopes.
        snow_lies_on(pieces, first, up, CAP_FACES_UP.min(na.y).min(nb.y));
        let n = butt.len();
        // The skirts, each side's edge down into its slope, lit as the
        // slope is (thinner than a pixel, shaded as they face they showed
        // as a dashed dark line along the cap's edges).
        for (k, normal, outward) in [(0, na, da), (n - 1, nb, db)] {
            let (a, b) = (butt[k], tail[k]);
            let (low_a, low_b) = (tucked(a, normal), tucked(b, normal));
            pieces.triangle_shaded([low_a, low_b, b], outward, normal, &uv_of);
            pieces.triangle_shaded([low_a, b, a], outward, normal, &uv_of);
        }
        // The butt's end: filled down into the slopes (bedded, as ridge
        // tiles are), facing back down the line. Shaded as the cap's top
        // is: the face is thinner than a pixel from any way off, so shaded
        // as it faces (down the hip, out of the light) it showed as rows
        // of dark dots along every joint rather than a butt edge.
        let base = trimmed(start + along * s0 - up * skirt);
        let mut end_row = vec![tucked(butt[0], na)];
        end_row.extend(butt.iter().copied());
        end_row.push(tucked(butt[n - 1], nb));
        for i in 0..end_row.len() - 1 {
            pieces.triangle_shaded([base, end_row[i], end_row[i + 1]], -along, up, &uv_of);
        }
        if s1 >= length - 1e-3 {
            let base = start + along * s1 - up * skirt;
            let mut end_row = vec![tucked(tail[0], na)];
            end_row.extend(tail.iter().copied());
            end_row.push(tucked(tail[n - 1], nb));
            for i in 0..end_row.len() - 1 {
                pieces.triangle_facing([base, end_row[i], end_row[i + 1]], along, &uv_of);
            }
        }
    }
}

/// How far (metres) a cap's skirts reach down into the slopes under it.
const SKIRT: f32 = 0.03;

/// How far (metres) round ridge tiles are bedded into the slopes.
const BEDDED: f32 = 0.02;

/// The least a cap's corners face up (their normals' height), so the snow
/// lies on its sides as on the slopes (shader.wgsl's `snow_cap` lifts
/// only what faces up past 0.45; a round ridge tile's foot faces out
/// nearly level and stood bare out of the snow).
const CAP_FACES_UP: f32 = 0.65;

/// Turns the normals of `pieces`' corners from `first` on toward `up`,
/// each only as far as brings it to face up by `least`.
fn snow_lies_on(pieces: &mut Pieces, first: usize, up: Vec3, least: f32) {
    for normal in &mut pieces.body.normals[first..] {
        let n = Vec3::from(*normal);
        if n.y >= least || up.y <= least {
            continue;
        }
        // The least turn toward `up` that faces it up enough.
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..16 {
            let t = (low + high) / 2.0;
            if n.lerp(up, t).normalize_or_zero().y >= least {
                high = t;
            } else {
                low = t;
            }
        }
        *normal = n.lerp(up, high).normalize_or_zero().into();
    }
}

impl Pieces {
    /// The triangle `corners` turned to face `outward`, lit as though it
    /// faced `normal`.
    fn triangle_shaded(
        &mut self,
        [a, b, c]: [Vec3; 3],
        outward: Vec3,
        normal: Vec3,
        uv: &dyn Fn(Vec3) -> Vec2,
    ) {
        if (b - a).cross(c - a).length_squared() < 1e-12 {
            return;
        }
        let corners = if (b - a).cross(c - a).dot(outward) >= 0.0 {
            [a, b, c]
        } else {
            [a, c, b]
        };
        let ids = corners.map(|p| self.vertex(p, normal, uv(p)));
        self.body.indices.extend(ids);
    }

    /// The triangle `corners` turned to face `outward`.
    fn triangle_facing(&mut self, [a, b, c]: [Vec3; 3], outward: Vec3, uv: &dyn Fn(Vec3) -> Vec2) {
        if (b - a).cross(c - a).dot(outward) >= 0.0 {
            self.triangle([a, b, c], uv);
        } else {
            self.triangle([a, c, b], uv);
        }
    }
}
