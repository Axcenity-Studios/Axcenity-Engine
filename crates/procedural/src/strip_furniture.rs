//! What stands in a street's planting strip (`docs/architecture/splines.md`,
//! Terrain paths), laid by `roads.rs` with the strip itself:
//!
//! - **Street trees** (`TreeGrateSpacing` apart, of `StreetTree`): the
//!   engine's own trees, grown from a recipe the editor writes into the
//!   project (`assets/trees/StreetMaple.axtree` and its model, and two
//!   more looks of it, `StreetMaple2` and `StreetMaple3`, from other
//!   seeds), young (a 200 mm trunk) and limbed up over the sidewalk. Each is a MeshPart named StreetTree that
//!   doesn't collide (its hull would be its whole crown) over a trunk
//!   ("TreeTrunks") that does. In a paver strip each stands in a cast iron
//!   grate ([`streetscape::tree_grates`](crate::streetscape::tree_grates)):
//!   a grate is laid only under a tree.
//! - **Benches** (`StripBenches`, in a paver strip): a park bench of
//!   narrow oak slats rolling from the seat into the back on cast iron
//!   frames with scrolled armrests, facing the sidewalk, in every third
//!   gap between trees (or every 30 m with none).
//!
//! All of it keeps clear of the last 7.5 m before a junction (corners,
//! their curb ramps and drivers' sight lines) and of the street lights the
//! strip holds. Sizes are real ones: a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use crate::roads::Piece;
use crate::streetscape::{Seat, add, at_along, right_of};
use crate::tree::{self, Preset, TreeRecipe};

/// The kind of tree a street's planting strip holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StreetTree {
    #[default]
    Maple,
    Oak,
    Birch,
    Poplar,
}

impl StreetTree {
    pub const ALL: [StreetTree; 4] = [
        StreetTree::Maple,
        StreetTree::Oak,
        StreetTree::Birch,
        StreetTree::Poplar,
    ];

    pub fn from_name(name: &str) -> StreetTree {
        StreetTree::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        self.preset().name()
    }

    fn preset(self) -> Preset {
        match self {
            StreetTree::Maple => Preset::Maple,
            StreetTree::Oak => Preset::Oak,
            StreetTree::Birch => Preset::Birch,
            StreetTree::Poplar => Preset::Poplar,
        }
    }

    /// The name of its first look's recipe and model files in the
    /// project's trees folder, such as `StreetMaple`.
    pub fn file_stem(self) -> String {
        self.look_stem(0)
    }

    /// Its first look's model's `MeshId`.
    pub fn mesh_id(self) -> String {
        self.look_mesh_id(0)
    }

    /// The name of look `look`'s files (0 to [`LOOKS`] - 1): `StreetMaple`,
    /// then `StreetMaple2`, `StreetMaple3`.
    pub fn look_stem(self, look: u64) -> String {
        let stem = format!("Street{}", self.preset().file_stem());
        if look == 0 {
            stem
        } else {
            format!("{stem}{}", look + 1)
        }
    }

    /// Look `look`'s model's `MeshId`.
    pub fn look_mesh_id(self, look: u64) -> String {
        format!("{TREES_FOLDER}/{}.glb", self.look_stem(look))
    }

    /// The kind and look whose model `mesh_id` is, if it's a street tree's.
    pub fn of_mesh_id(mesh_id: &str) -> Option<(StreetTree, u64)> {
        StreetTree::ALL.into_iter().find_map(|kind| {
            (0..LOOKS)
                .find(|&look| kind.look_mesh_id(look) == mesh_id)
                .map(|look| (kind, look))
        })
    }

    /// Look `look`'s recipe: [`StreetTree::recipe`] with a seed of its
    /// own, so a street's trees aren't all one tree.
    pub fn look_recipe(self, look: u64) -> TreeRecipe {
        let mut recipe = self.recipe();
        recipe.seed = recipe.seed.wrapping_add(look);
        recipe
    }

    /// The recipe its trees grow from: its kind's, young (8.5 m tall on a
    /// trunk 200 mm across, flaring only a little at its foot), with a
    /// young street tree's crown: taller than it is wide, widest below its
    /// middle and a leader running up through it, as nursery-grown street
    /// trees are (a grown one's broad dome on a young trunk read as an
    /// umbrella on a pole). Limbed up 2.7 m, its crown a little higher, so
    /// the leaves hanging from it end 2.4 m or more up, clear over the
    /// sidewalk. A kind with a street size
    /// ([`TreeRecipe::street_size`]) starts from that one, so a street of
    /// them is drawn and shadowed with that size's lighter copies rather
    /// than the full-size tree's.
    pub fn recipe(self) -> TreeRecipe {
        let mut recipe = TreeRecipe::street_size(self.preset())
            .unwrap_or_else(|| TreeRecipe::preset(self.preset()));
        recipe.name = format!("Street {}", self.name());
        recipe.set_height(TREE_HEIGHT);
        recipe.trunk.radius = TRUNK_RADIUS;
        recipe.trunk.flare = recipe.trunk.flare.min(TRUNK_FLARE);
        recipe.trunk.buttress = 0.0;
        let clear = CROWN_CLEAR / TREE_HEIGHT;
        let hang = LEAF_HANG / TREE_HEIGHT;
        recipe.growth.crown_base = recipe.growth.crown_base.max(clear + hang);
        recipe.growth.crown_width = recipe.growth.crown_width.min(YOUNG_CROWN_WIDTH);
        recipe.growth.leader = recipe.growth.leader.max(YOUNG_LEADER);
        recipe.growth.widest = YOUNG_WIDEST;
        if let Some(limbs) = recipe.levels.first_mut() {
            limbs.start = limbs.start.max(clear);
        }
        recipe
    }

    /// Look `look`'s model's middle (from the trunk's foot) and size, in
    /// units, as its recipe grows it: grown once a run.
    fn bounds(self, look: u64) -> Option<Bounds> {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        type Grown = HashMap<(StreetTree, u64), Option<Bounds>>;
        static GROWN: OnceLock<Mutex<Grown>> = OnceLock::new();
        let grown = GROWN.get_or_init(Default::default);
        if let Some(bounds) = grown.lock().ok()?.get(&(self, look)) {
            return *bounds;
        }
        let recipe = self.look_recipe(look);
        let bounds = tree::generate(&recipe, 0)
            .to_model(&recipe)
            .ok()
            .map(|model| (model.center, model.size));
        grown.lock().ok()?.insert((self, look), bounds);
        bounds
    }
}

/// A model's middle and size, in units.
type Bounds = ([f32; 3], [f32; 3]);

/// How many looks of each kind a street mixes: each its own recipe and
/// model, grown from another seed, so neighbours differ in their limbs and
/// outline and not only in how they're turned.
pub const LOOKS: u64 = 3;

/// Where a project keeps its trees' recipes and models.
pub const TREES_FOLDER: &str = "assets/trees";

/// Units tall a street tree grows, across its trunk at the ground, and how
/// high its lowest limbs start.
const TREE_HEIGHT: f32 = 8.5 / 0.35;
const TRUNK_RADIUS: f32 = 0.1 / 0.35;
const TRUNK_FLARE: f32 = 0.15;
const CROWN_CLEAR: f32 = 2.7 / 0.35;
/// How far a crown's lowest leaves hang below where it starts, about: its
/// start is lifted by this over [`CROWN_CLEAR`].
const LEAF_HANG: f32 = 0.7 / 0.35;
/// A young street tree's crown ([`StreetTree::recipe`]): its widest
/// half-width at most this share of its trunk (about 0.6 of its height
/// across), its trunk carrying on as a leader at least this share of the
/// crown, and widest this far up it.
const YOUNG_CROWN_WIDTH: f32 = 0.18;
const YOUNG_LEADER: f32 = 0.6;
const YOUNG_WIDEST: f32 = 0.4;
/// The trunk a tree collides as: a little inside its bark, up to its
/// limbs.
const TRUNK_COLLIDER: f64 = 0.07 / 0.35;
const TRUNK_COLLIDER_HEIGHT: f64 = 2.4 / 0.35;

/// Units kept clear before a junction (7.5 m: its corner, curb ramps and
/// drivers' sight lines), round a street light (3 m), and at the least
/// between trees (4.5 m).
pub(crate) const JUNCTION_CLEAR: f64 = 7.5 / 0.35;
const LIGHT_CLEAR: f64 = 3.0 / 0.35;
pub(crate) const LEAST_SPACING: f64 = 4.5 / 0.35;
/// The narrowest strip a tree is planted in (900 mm) and a bench is set
/// in (1.2 m).
pub(crate) const TREE_STRIP: f64 = 0.9 / 0.35;
pub(crate) const BENCH_STRIP: f64 = 1.2 / 0.35;
/// A bench in every this many gaps between trees, or this far apart with
/// none.
const BENCH_EVERY: usize = 3;
const BENCH_SPACING: f64 = 30.0 / 0.35;

/// A park bench, 1.8 m long: narrow oak slats along one curve that rolls
/// over at the seat's front (a waterfall edge), dips a little to the
/// back, and turns up into a back leaning about 15 degrees, ending flush
/// with two cast iron end frames, a slim iron strap under the slats
/// between them (it stops short of the ground), and an iron rail along
/// the back's top between knobbed end posts. Each end is cast in
/// one piece: an armrest leaving the back post high up, dipping, swelling
/// forward and rolling down into an S-shaped front leg (thickest where it
/// turns), a back leg splaying behind, an arched brace between them, and
/// a flared foot under each leg.
const BENCH_LONG: f64 = 1.8 / 0.35;
/// The curve the slats lie on, metres from under the seat's middle (X
/// forward, the way a sitter faces; Y up): the slats' undersides.
const SLAT_BED: [(f64, f64); 11] = [
    (0.27, 0.395),
    (0.245, 0.44),
    (0.19, 0.458),
    (0.0, 0.452),
    (-0.15, 0.435),
    (-0.215, 0.445),
    (-0.245, 0.5),
    (-0.275, 0.62),
    (-0.305, 0.75),
    (-0.325, 0.85),
    (-0.346, 0.95),
];
/// A slat's width round the curve and its thickness, its edges rounded;
/// the gaps between slats on the seat and, wider, on the back.
const SLAT: f64 = 0.058 / 0.35;
const SLAT_THICK: f64 = 0.03 / 0.35;
const SLAT_ROUND: f64 = 0.006 / 0.35;
const SEAT_GAP: f64 = 0.012 / 0.35;
const BACK_GAP: f64 = 0.03 / 0.35;
/// A cast member: 48 mm in its frame's plane and 30 mm across it, its
/// corners cut; the armrest's turn into the leg swells to 80 mm. The
/// middle strap is a 10 by 40 mm flat bar.
const CASTING: f64 = 0.048 / 0.35;
const CASTING_ACROSS: f64 = 0.03 / 0.35;
const CASTING_SWELL: f64 = 0.08 / 0.35;
const STRAP: (f64, f64) = (0.01 / 0.35, 0.04 / 0.35);
/// The end frame's lines (metres, as [`SLAT_BED`]): the armrest from high
/// on the back post, dipping, swelling forward and rolling down into the
/// front leg, its foot kicked forward; the back leg; the brace between.
const ARM_AND_FRONT_LEG: [(f64, f64); 15] = [
    (-0.31, 0.765),
    (-0.22, 0.69),
    (-0.1, 0.64),
    (0.03, 0.645),
    (0.15, 0.67),
    (0.25, 0.675),
    (0.31, 0.64),
    (0.32, 0.585),
    (0.29, 0.53),
    (0.255, 0.47),
    (0.24, 0.38),
    (0.25, 0.26),
    (0.27, 0.15),
    (0.3, 0.05),
    (0.335, 0.012),
];
/// Where along [`ARM_AND_FRONT_LEG`] (by point) the casting swells.
const ARM_SWELL: (usize, usize) = (5, 10);
const BACK_LEG: [(f64, f64); 5] = [
    (-0.14, 0.43),
    (-0.18, 0.33),
    (-0.23, 0.19),
    (-0.28, 0.07),
    (-0.325, 0.012),
];
const BRACE: [(f64, f64); 5] = [
    (0.245, 0.27),
    (0.12, 0.215),
    (0.0, 0.2),
    (-0.12, 0.225),
    (-0.205, 0.26),
];

/// The slats' oak, in three shades so each slat differs a little, and
/// the frames' cast iron and the bolts' zinc-plated heads.
const SLAT_WOODS: [(&str, Color3); 3] = [
    ("Benches", Color3::new(0.36, 0.23, 0.13)),
    ("BenchesLight", Color3::new(0.43, 0.29, 0.17)),
    ("BenchesDark", Color3::new(0.29, 0.18, 0.1)),
];
const BENCH_IRON: Color3 = Color3::new(0.06, 0.06, 0.06);
const BOLT_ZINC: Color3 = Color3::new(0.72, 0.72, 0.74);
const BARK: Color3 = Color3::new(0.3, 0.26, 0.22);

/// Where a strip's trees and benches go, along the line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StripPlan {
    pub(crate) trees: Vec<f64>,
    pub(crate) benches: Vec<f64>,
}

/// Plans a strip `width` across laid along each of `stretches` of a line
/// `length` long: a tree every `spacing` units (0 for none), centred in
/// each stretch and [`JUNCTION_CLEAR`] in from an end where it meets a
/// junction (a little in from the road's own ends), none within
/// [`LIGHT_CLEAR`] of a light at `lights` (along the line); and with
/// `benches`, a bench halfway along every [`BENCH_EVERY`]th gap between
/// trees that has room (or every [`BENCH_SPACING`] with no trees), also
/// clear of the lights.
pub(crate) fn plan(
    length: f64,
    stretches: &[(f64, f64)],
    width: f64,
    spacing: f64,
    benches: bool,
    lights: &[f64],
) -> StripPlan {
    let mut plan = StripPlan::default();
    let clear_of_lights = |at: f64| {
        lights
            .iter()
            .all(|&light| (light - at).abs() >= LIGHT_CLEAR)
    };
    let benches = benches && width >= BENCH_STRIP;
    let trees = spacing > 0.0 && width >= TREE_STRIP;
    let spacing = spacing.max(LEAST_SPACING);
    let road_end = crate::streetscape::GRATE_HOLE + 1.0;
    for &(a, b) in stretches {
        let clear = |at_end: bool| if at_end { road_end } else { JUNCTION_CLEAR };
        let (a, b) = (a + clear(a < 1e-6), b - clear(b > length - 1e-6));
        if b < a {
            continue;
        }
        let spots = |step: f64| {
            let count = ((b - a) / step).floor() as usize + 1;
            let start = a + (b - a - (count - 1) as f64 * step) / 2.0;
            (0..count).map(move |k| start + k as f64 * step)
        };
        if !trees {
            if benches {
                plan.benches
                    .extend(spots(BENCH_SPACING).filter(|&at| clear_of_lights(at)));
            }
            continue;
        }
        let here: Vec<f64> = spots(spacing).filter(|&at| clear_of_lights(at)).collect();
        if benches {
            let room = BENCH_LONG + 2.0 * crate::streetscape::GRATE_HOLE + 1.0;
            plan.benches.extend(
                here.windows(2)
                    .enumerate()
                    .filter(|(k, _)| k % BENCH_EVERY == 1)
                    .map(|(_, gap)| (gap[0], gap[1]))
                    .filter(|&(x, y)| y - x >= room && clear_of_lights((x + y) / 2.0))
                    .map(|(x, y)| (x + y) / 2.0),
            );
        }
        plan.trees.extend(here);
    }
    plan
}

/// A street tree to stand: its trunk's foot, how far it's turned (degrees
/// about up), how much bigger or smaller than its model it's drawn and
/// which of its kind's [`LOOKS`] it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TreeSpot {
    pub(crate) foot: DVec3,
    pub(crate) turn: f64,
    pub(crate) scale: f64,
    pub(crate) look: u64,
}

/// Where the strip's middle is `along` units along `open`, `middle` units
/// out from it at `top`, and its right and way there.
fn seat_at(open: &[DVec3], along: f64, middle: f64, top: f64) -> Seat {
    let (at, way) = at_along(open, along);
    let right = right_of(way);
    Seat {
        top: DVec3::new(at.x, at.y + top, at.z) + right * middle,
        right,
        way,
    }
}

/// The trees of `plan` in a strip `middle` units out along `open` (left
/// below 0), on ground `top` units up, each turned and sized a little
/// differently and one of [`LOOKS`] (by where it stands, so a road always
/// looks the same), and their trunks' colliders into `pieces`.
pub(crate) fn trees(
    open: &[DVec3],
    alongs: &[f64],
    middle: f64,
    top: f64,
    pieces: &mut Vec<Piece>,
) -> Vec<TreeSpot> {
    let mut spots = Vec::new();
    for &along in alongs {
        let seat = seat_at(open, along, middle, top);
        let hash = crate::streetscape::place_hash(seat.top);
        let share = |shift: u32| ((hash >> shift) & 0xffff) as f64 / 65535.0;
        spots.push(TreeSpot {
            foot: seat.top,
            turn: share(0) * 360.0,
            scale: 0.9 + share(16) * 0.2,
            look: (hash >> 32) % LOOKS,
        });
        let round: Vec<DVec2> = (0..10)
            .map(|k| {
                let angle = k as f64 / 10.0 * std::f64::consts::TAU;
                DVec2::new(angle.cos(), angle.sin()) * TRUNK_COLLIDER
            })
            .collect();
        if let Ok(trunk) = profile::sweep(
            &round,
            &[
                seat.top - DVec3::Y * 0.3,
                seat.top + DVec3::Y * TRUNK_COLLIDER_HEIGHT,
            ],
            &Sweep {
                up: seat.way,
                ..Sweep::default()
            },
        ) {
            put(
                pieces,
                "TreeTrunks",
                trunk,
                Material::Wood,
                BARK,
                true,
                false,
            );
        }
    }
    spots
}

/// What a StreetTree MeshPart of `kind` at `spot` is set to: its model,
/// where its middle is and its size (its model's, scaled), and its turn.
/// None when its recipe grows no tree.
pub(crate) fn tree_part(kind: StreetTree, spot: &TreeSpot) -> Option<(String, DVec3, DVec3, f64)> {
    let (center, size) = kind.bounds(spot.look)?;
    let turn = spot.turn.to_radians();
    let center = DVec3::new(
        f64::from(center[0]),
        f64::from(center[1]),
        f64::from(center[2]),
    ) * spot.scale;
    // Turned about up, as the part's Orientation turns its model.
    let turned = DVec3::new(
        center.x * turn.cos() + center.z * turn.sin(),
        center.y,
        -center.x * turn.sin() + center.z * turn.cos(),
    );
    let size = DVec3::new(f64::from(size[0]), f64::from(size[1]), f64::from(size[2])) * spot.scale;
    Some((
        kind.look_mesh_id(spot.look),
        spot.foot + turned,
        size,
        spot.turn,
    ))
}

/// The benches of `plan` in a strip `middle` units out along `open` (left
/// below 0), on pavers `top` units up, each facing the sidewalk (away
/// from the road), into `pieces`.
pub(crate) fn benches(
    open: &[DVec3],
    alongs: &[f64],
    middle: f64,
    top: f64,
    pieces: &mut Vec<Piece>,
) {
    let out = middle.signum();
    for &along in alongs {
        let seat = seat_at(open, along, middle, top);
        // X towards the sidewalk (the way a sitter faces), Z along: on the
        // left, turned half round (not mirrored, so its faces still face
        // out).
        let facing = Seat {
            right: seat.right * out,
            way: seat.way * out,
            ..seat
        };
        let (slats, frames, bolts) = bench(&facing);
        for ((name, color), body) in SLAT_WOODS.iter().zip(slats) {
            put(pieces, name, body, Material::Wood, *color, true, true);
        }
        put(
            pieces,
            "BenchFrames",
            frames,
            Material::Metal,
            BENCH_IRON,
            true,
            true,
        );
        put(
            pieces,
            "BenchBolts",
            bolts,
            Material::Metal,
            BOLT_ZINC,
            false,
            false,
        );
    }
}

/// A bench at `seat` (its X the way a sitter faces, its middle under the
/// seat's middle): its slats in each of [`SLAT_WOODS`]' shades, its cast
/// iron (end frames, middle strap, the back's top rail and its knobs),
/// and its bolt heads.
fn bench(seat: &Seat) -> ([Body; 3], Body, Body) {
    let mut slats: [Body; 3] = Default::default();
    let (mut iron, mut bolts) = (Body::default(), Body::default());
    let half_long = BENCH_LONG / 2.0;
    let metres = |points: &[(f64, f64)]| -> Vec<DVec2> {
        points
            .iter()
            .map(|&(x, y)| DVec2::new(x, y) / 0.35)
            .collect()
    };
    let in_plane = |p: DVec2| seat.right * p.x + DVec3::Y * p.y;
    let bed = smooth(&metres(&SLAT_BED), 6);
    let mut along = vec![0.0];
    for w in bed.windows(2) {
        along.push(along.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    let length = along.last().copied().unwrap_or(0.0);
    let at = |d: f64| -> (DVec2, DVec2) {
        let k = along
            .windows(2)
            .position(|w| d <= w[1])
            .unwrap_or(along.len().saturating_sub(2));
        let t = ((d - along[k]) / (along[k + 1] - along[k]).max(1e-9)).clamp(0.0, 1.0);
        let tangent = (bed[k + 1] - bed[k]).normalize_or_zero();
        (bed[k].lerp(bed[k + 1], t), tangent)
    };
    // The tangent runs from the seat's front over to the back's top, so
    // its right is the sitter's side.
    let face_of = |tangent: DVec2| DVec2::new(tangent.y, -tangent.x);
    // The end frames stand with their outer faces at the slats' ends.
    let frame_z = [
        -half_long + CASTING_ACROSS / 2.0,
        0.0,
        half_long - CASTING_ACROSS / 2.0,
    ];
    let slat_ends = half_long;
    let hash = crate::streetscape::place_hash(seat.top);
    // The slats, one every pitch along the bed from its front edge, each
    // turned to the curve where it lies, its grain along it, its shade and
    // where its grain starts stirred by where it is.
    let mut d = SLAT / 2.0;
    let mut k = 0u64;
    let mut top_slat = (DVec2::ZERO, DVec2::Y);
    while d + SLAT / 2.0 <= length + 1e-6 {
        let (p, tangent) = at(d);
        let face = face_of(tangent);
        let middle = seat.top + in_plane(p + face * (SLAT_THICK / 2.0));
        let line = [middle - seat.way * slat_ends, middle + seat.way * slat_ends];
        let stir = crate::roads::plank_noise(hash ^ k.wrapping_mul(0x9E37_79B9));
        let shade = if stir < 0.2 {
            1
        } else if stir < 0.4 {
            2
        } else {
            0
        };
        let mut slat = tube(&line, in_plane(face), &[(SLAT, SLAT_THICK); 2], SLAT_ROUND);
        for uv in &mut slat.uvs {
            // Finer across the slat than along it, so several of the
            // grain's lines run down each slat.
            uv[0] *= 4.0;
            uv[1] += (stir * 7.0) as f32;
        }
        add(&mut slats[shade], slat);
        // A carriage bolt's round head over each frame.
        for &z in &frame_z {
            let head = seat.top + in_plane(p + face * SLAT_THICK) + seat.way * z;
            let out = in_plane(face);
            add(
                &mut bolts,
                turned(
                    &[head, head + out * (0.004 / 0.35)],
                    seat.way,
                    &[(0.016 / 0.35, 0.016 / 0.35), (0.009 / 0.35, 0.009 / 0.35)],
                    0.004 / 0.35,
                ),
            );
        }
        top_slat = (p, tangent);
        let gap = if tangent.y > 0.6 { BACK_GAP } else { SEAT_GAP };
        d += SLAT + gap;
        k += 1;
    }
    // The frames: each line a casting swept along it, smoothed. The rail
    // under the slats (`depth` thick) follows the bed just below them.
    let rail_of = |depth: f64| -> Vec<DVec2> {
        bed.iter()
            .enumerate()
            .map(|(k, &p)| {
                let t = (bed[(k + 1).min(bed.len() - 1)] - bed[k.saturating_sub(1)])
                    .normalize_or_zero();
                p - face_of(t) * (depth / 2.0)
            })
            .collect()
    };
    let rail = rail_of(CASTING);
    let steps = 4;
    let arm = smooth(&metres(&ARM_AND_FRONT_LEG), steps);
    // The arm's casting: its own width, swelling round the turn into the
    // leg and easing back either side.
    let (swell_from, swell_to) = (ARM_SWELL.0 * steps, ARM_SWELL.1 * steps);
    let arm_sizes: Vec<(f64, f64)> = (0..arm.len())
        .map(|i| {
            let t = if (swell_from..=swell_to).contains(&i) {
                let x = (i - swell_from) as f64 / (swell_to - swell_from) as f64;
                (x * std::f64::consts::PI).sin()
            } else {
                0.0
            };
            (
                CASTING + (CASTING_SWELL - CASTING) * t,
                CASTING_ACROSS * (1.0 + 0.25 * t),
            )
        })
        .collect();
    let back_leg = smooth(&metres(&BACK_LEG), steps);
    let brace = smooth(&metres(&BRACE), steps);
    let chamfer = 0.008 / 0.35;
    // The middle strap: a flat bar along the slats' underside.
    let strap = rail_of(STRAP.0);
    add(
        &mut iron,
        tube(
            &strap
                .iter()
                .map(|p| seat.at(p.x, p.y, 0.0))
                .collect::<Vec<_>>(),
            seat.way,
            &vec![STRAP; strap.len()],
            0.002 / 0.35,
        ),
    );
    for z in [frame_z[0], frame_z[2]] {
        let place =
            |line: &[DVec2]| -> Vec<DVec3> { line.iter().map(|p| seat.at(p.x, p.y, z)).collect() };
        let plain = |n: usize| vec![(CASTING, CASTING_ACROSS); n];
        add(
            &mut iron,
            tube(&place(&rail), seat.way, &plain(rail.len()), chamfer),
        );
        add(
            &mut iron,
            tube(&place(&back_leg), seat.way, &plain(back_leg.len()), chamfer),
        );
        add(&mut iron, tube(&place(&arm), seat.way, &arm_sizes, chamfer));
        add(
            &mut iron,
            tube(&place(&brace), seat.way, &plain(brace.len()), chamfer),
        );
        // A flared foot under each leg.
        for foot in [ARM_AND_FRONT_LEG[ARM_AND_FRONT_LEG.len() - 1], BACK_LEG[4]] {
            let foot = seat.at(foot.0 / 0.35, 0.0, z);
            add(
                &mut iron,
                tube(
                    &[foot, foot + DVec3::Y * (0.014 / 0.35)],
                    seat.way,
                    &[(0.1 / 0.35, 0.06 / 0.35), (0.07 / 0.35, 0.04 / 0.35)],
                    0.008 / 0.35,
                ),
            );
        }
    }
    // The back's top rail, along the bench behind its top slat from end
    // post to end post, and a round knob on each end post.
    let (p, tangent) = top_slat;
    let rail_at = seat.top
        + in_plane(p + tangent * (SLAT / 2.0 + 0.02 / 0.35) - face_of(tangent) * (0.005 / 0.35));
    let ends = frame_z[2];
    add(
        &mut iron,
        tube(
            &[rail_at - seat.way * ends, rail_at + seat.way * ends],
            in_plane(tangent),
            &[(0.03 / 0.35, 0.03 / 0.35); 2],
            0.008 / 0.35,
        ),
    );
    for side in [-1.0, 1.0] {
        let base = rail_at + seat.way * (side * ends);
        let knob: Vec<DVec3> = [0.0, 0.012, 0.024, 0.036, 0.046]
            .iter()
            .map(|&h| base + DVec3::Y * (h / 0.35))
            .collect();
        let r = [0.034, 0.03, 0.044, 0.036, 0.012].map(|w: f64| (w / 0.35, w / 0.35));
        add(&mut iron, turned(&knob, seat.way, &r, 0.004 / 0.35));
    }
    (slats, iron, bolts)
}

/// A solid along `path` of an eight-sided section (a rectangle with its
/// corners cut by `chamfer`), each point's section `sizes[i]` (across the
/// path, along `side`): smoothly shaded round it, its texture's V along
/// the path (so a wood's grain runs along a slat) and U round it, capped
/// at both ends.
fn tube(path: &[DVec3], side: DVec3, sizes: &[(f64, f64)], chamfer: f64) -> Body {
    shaded_tube(path, side, sizes, chamfer, false)
}

/// A [`tube`] shaded round all the way (a turned knob, a bolt's head).
fn turned(path: &[DVec3], side: DVec3, sizes: &[(f64, f64)], chamfer: f64) -> Body {
    shaded_tube(path, side, sizes, chamfer, true)
}

/// A [`tube`], shaded round all the way (`rounded`) or with flat sides.
fn shaded_tube(
    path: &[DVec3],
    side: DVec3,
    sizes: &[(f64, f64)],
    chamfer: f64,
    rounded: bool,
) -> Body {
    let mut body = Body::default();
    let n = path.len().min(sizes.len());
    if n < 2 {
        return body;
    }
    let tangent =
        |i: usize| (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or_zero();
    // The section's corners, for a size.
    let section = |(w, h): (f64, f64)| -> [DVec2; 8] {
        let (x, y) = (w / 2.0, h / 2.0);
        let c = chamfer.min(x * 0.6).min(y * 0.6);
        [
            (x, -y + c),
            (x, y - c),
            (x - c, y),
            (-x + c, y),
            (-x, y - c),
            (-x, -y + c),
            (-x + c, -y),
            (x - c, -y),
        ]
        .map(|(px, py)| DVec2::new(px, py))
    };
    let mut rings: Vec<Vec<(DVec3, DVec3)>> = Vec::with_capacity(n);
    // Each ring's four flat sides' normals: the sides are shaded flat and
    // the cut corners round from one side's normal to the next's.
    let mut flats: Vec<[DVec3; 4]> = Vec::with_capacity(n);
    for i in 0..n {
        let t = tangent(i);
        let across = t.cross(side).normalize_or_zero();
        let up = across.cross(t).normalize_or_zero();
        flats.push([across, up, -across, -up]);
        // Shaded round: out from the section's middle as from an ellipse
        // through its corners, tipped back along the path as the section
        // grows or shrinks (a knob's swell).
        let (before, after) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let grow =
            (sizes[after].0 - sizes[before].0) / 2.0 / path[after].distance(path[before]).max(1e-9);
        let (w, h) = (sizes[i].0 / 2.0, sizes[i].1 / 2.0);
        rings.push(
            section(sizes[i])
                .into_iter()
                .map(|p| {
                    let out = across * (p.x / (w * w)) + up * (p.y / (h * h));
                    let out = out.normalize_or_zero();
                    (
                        path[i] + across * p.x + up * p.y,
                        (out - t * grow).normalize_or_zero(),
                    )
                })
                .collect(),
        );
    }
    let mut run = vec![0.0];
    for w in path[..n].windows(2) {
        run.push(run.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    let tile = 4.0;
    let tri = |p: [(DVec3, DVec3, [f64; 2]); 3], facing: DVec3, body: &mut Body| {
        let mut p = p;
        if (p[1].0 - p[0].0).cross(p[2].0 - p[0].0).dot(facing) < 0.0 {
            p.swap(1, 2);
        }
        for (q, normal, uv) in p {
            body.indices.push(body.positions.len() as u32);
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs
                .push([(uv[0] / tile) as f32, (uv[1] / tile) as f32]);
        }
    };
    let m = rings[0].len();
    for i in 0..n - 1 {
        let mut round = 0.0;
        for j in 0..m {
            let j1 = (j + 1) % m;
            let step = rings[i][j].0.distance(rings[i][j1].0);
            // Edge j runs from corner j to j + 1: even edges are the flat
            // sides, odd ones the cut corners between two sides.
            let (start, end) = if j % 2 == 0 {
                (j / 2, j / 2)
            } else {
                (j / 2, j.div_ceil(2) % 4)
            };
            let corner = |r: usize, c: usize, side: usize, u: f64| {
                let normal = if rounded {
                    rings[r][c].1
                } else {
                    flats[r][side]
                };
                (rings[r][c].0, normal, [u, run[r]])
            };
            let quad = [
                corner(i, j, start, round),
                corner(i, j1, end, round + step),
                corner(i + 1, j1, end, round + step),
                corner(i + 1, j, start, round),
            ];
            let facing = flats[i][start] + flats[i][end];
            tri([quad[0], quad[1], quad[2]], facing, &mut body);
            tri([quad[0], quad[2], quad[3]], facing, &mut body);
            round += step;
        }
    }
    for (i, facing) in [(0, -tangent(0)), (n - 1, tangent(n - 1))] {
        let ring = &rings[i];
        let centre = ring.iter().map(|r| r.0).sum::<DVec3>() / m as f64;
        for j in 0..m {
            let (a, b) = (ring[j].0, ring[(j + 1) % m].0);
            let uv = |q: DVec3| [(q - centre).dot(side) * 4.0, (q - centre).length()];
            tri(
                [
                    (centre, facing, [0.0, 0.0]),
                    (a, facing, uv(a)),
                    (b, facing, uv(b)),
                ],
                facing,
                &mut body,
            );
        }
    }
    body
}

/// A smooth line through `points` (Catmull-Rom), `steps` stretches
/// between each two.
fn smooth(points: &[DVec2], steps: usize) -> Vec<DVec2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let get = |k: isize| points[k.clamp(0, n as isize - 1) as usize];
    let mut out = Vec::with_capacity((n - 1) * steps + 1);
    for k in 0..n - 1 {
        let (p0, p1, p2, p3) = (
            get(k as isize - 1),
            get(k as isize),
            get(k as isize + 1),
            get(k as isize + 2),
        );
        for i in 0..steps {
            let t = i as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                (p1 * 2.0
                    + (p2 - p0) * t
                    + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                    + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                    * 0.5,
            );
        }
    }
    out.push(points[n - 1]);
    out
}

/// Adds `body` to the piece called `name` in `pieces`, or makes it.
fn put(
    pieces: &mut Vec<Piece>,
    name: &'static str,
    body: Body,
    material: Material,
    color: Color3,
    collides: bool,
    shadow: bool,
) {
    if body.indices.is_empty() {
        return;
    }
    if let Some(have) = pieces.iter_mut().find(|p| p.name == name) {
        add(&mut have.body, body);
    } else {
        pieces.push(Piece {
            name,
            body,
            material,
            color,
            variant: String::new(),
            collides,
            shadow,
            retroreflection: 0.0,
        });
    }
}
