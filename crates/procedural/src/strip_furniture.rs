//! What stands in a street's planting strip (`docs/architecture/splines.md`,
//! Terrain paths), laid by `roads.rs` with the strip itself:
//!
//! - **Street trees** (`TreeGrateSpacing` apart, of `StreetTree`): the
//!   engine's own trees, grown from a recipe the editor writes into the
//!   project (`assets/trees/StreetMaple.axtree` and its model), young (a
//!   200 mm trunk) and limbed up over the sidewalk. Each is a MeshPart named StreetTree that
//!   doesn't collide (its hull would be its whole crown) over a trunk
//!   ("TreeTrunks") that does. In a paver strip each stands in a cast iron
//!   grate ([`streetscape::tree_grates`](crate::streetscape::tree_grates)):
//!   a grate is laid only under a tree.
//! - **Benches** (`StripBenches`, in a paver strip): a park bench of
//!   narrow wooden slats rolling from the seat into the back on cast iron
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

    /// The name of its recipe and model files in the project's trees
    /// folder, such as `StreetMaple`.
    pub fn file_stem(self) -> String {
        format!("Street{}", self.preset().file_stem())
    }

    /// Its model's `MeshId`.
    pub fn mesh_id(self) -> String {
        format!("{TREES_FOLDER}/{}.glb", self.file_stem())
    }

    /// The recipe its trees grow from: its kind's, young (8.5 m tall on a
    /// trunk 200 mm across, flaring only a little at its foot) and limbed
    /// up 2.7 m, clear over the sidewalk.
    pub fn recipe(self) -> TreeRecipe {
        let mut recipe = TreeRecipe::preset(self.preset());
        recipe.name = format!("Street {}", self.name());
        recipe.set_height(TREE_HEIGHT);
        recipe.trunk.radius = TRUNK_RADIUS;
        recipe.trunk.flare = recipe.trunk.flare.min(TRUNK_FLARE);
        recipe.trunk.buttress = 0.0;
        let clear = CROWN_CLEAR / TREE_HEIGHT;
        recipe.growth.crown_base = recipe.growth.crown_base.max(clear);
        if let Some(limbs) = recipe.levels.first_mut() {
            limbs.start = limbs.start.max(clear);
        }
        recipe
    }

    /// Its model's middle (from the trunk's foot) and size, in units, as
    /// its recipe grows it: grown once a run.
    fn bounds(self) -> Option<Bounds> {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static GROWN: OnceLock<Mutex<HashMap<StreetTree, Option<Bounds>>>> = OnceLock::new();
        let grown = GROWN.get_or_init(Default::default);
        if let Some(bounds) = grown.lock().ok()?.get(&self) {
            return *bounds;
        }
        let recipe = self.recipe();
        let bounds = tree::generate(&recipe, 0)
            .to_model(&recipe)
            .ok()
            .map(|model| (model.center, model.size));
        grown.lock().ok()?.insert(self, bounds);
        bounds
    }
}

/// A model's middle and size, in units.
type Bounds = ([f32; 3], [f32; 3]);

/// Where a project keeps its trees' recipes and models.
pub const TREES_FOLDER: &str = "assets/trees";

/// Units tall a street tree grows, across its trunk at the ground, and how
/// high its lowest limbs start.
const TREE_HEIGHT: f32 = 8.5 / 0.35;
const TRUNK_RADIUS: f32 = 0.1 / 0.35;
const TRUNK_FLARE: f32 = 0.15;
const CROWN_CLEAR: f32 = 2.7 / 0.35;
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

/// A park bench, 1.8 m long: narrow wooden slats along one curve that
/// rolls over at the seat's front (a waterfall edge), dips a little to
/// the back, and turns up into a back leaning about 15 degrees, on three
/// cast iron frames (one under each end, one in the middle). Each end is
/// cast in one piece: a scrolled armrest curling down into an S-shaped
/// front leg, a back leg splaying behind, an arched brace between them,
/// and a flared foot under each leg.
const BENCH_LONG: f64 = 1.8 / 0.35;
/// The curve the slats lie on, metres from under the seat's middle (X
/// forward, the way a sitter faces; Y up): the slats' undersides.
const SLAT_BED: [(f64, f64); 10] = [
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
];
/// A slat's width round the curve, its thickness and the gap between two.
const SLAT: f64 = 0.058 / 0.35;
const SLAT_THICK: f64 = 0.03 / 0.35;
const SLAT_GAP: f64 = 0.014 / 0.35;
/// How far the slats run past the end frames.
const SLAT_OVERHANG: f64 = 0.06 / 0.35;
/// A cast member's section: 42 mm in its frame's plane, 26 mm across
/// it, its corners cut 7 mm.
const CASTING: (f64, f64) = (0.042 / 0.35, 0.026 / 0.35);
const CASTING_CORNER: f64 = 0.007 / 0.35;
/// The end frame's lines (metres, as [`SLAT_BED`]): the armrest from the
/// back up and forward, rolling over and curling down into the front
/// leg, its foot kicked forward; the back leg; the brace between them.
const ARM_AND_FRONT_LEG: [(f64, f64); 13] = [
    (-0.285, 0.6),
    (-0.18, 0.645),
    (-0.02, 0.655),
    (0.15, 0.645),
    (0.255, 0.62),
    (0.3, 0.575),
    (0.29, 0.53),
    (0.255, 0.48),
    (0.235, 0.4),
    (0.245, 0.28),
    (0.27, 0.15),
    (0.3, 0.05),
    (0.335, 0.012),
];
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

const SLAT_WOOD: Color3 = Color3::new(0.42, 0.27, 0.16);
const BENCH_IRON: Color3 = Color3::new(0.09, 0.09, 0.09);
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
/// about up) and how much bigger or smaller than its model it's drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TreeSpot {
    pub(crate) foot: DVec3,
    pub(crate) turn: f64,
    pub(crate) scale: f64,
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
/// differently (by where it stands, so a road always looks the same),
/// and their trunks' colliders into `pieces`.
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
    let (center, size) = kind.bounds()?;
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
    Some((kind.mesh_id(), spot.foot + turned, size, spot.turn))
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
        let (slats, ends) = bench(&facing);
        put(
            pieces,
            "Benches",
            slats,
            Material::Wood,
            SLAT_WOOD,
            true,
            true,
        );
        put(
            pieces,
            "BenchFrames",
            ends,
            Material::Metal,
            BENCH_IRON,
            true,
            true,
        );
    }
}

/// A bench at `seat` (its X the way a sitter faces, its middle under the
/// seat's middle): its wooden slats, and its cast iron frames with the
/// slats' bolt heads.
fn bench(seat: &Seat) -> (Body, Body) {
    let (mut slats, mut frames) = (Body::default(), Body::default());
    let half_long = BENCH_LONG / 2.0;
    let metres = |points: &[(f64, f64)]| -> Vec<DVec2> {
        points
            .iter()
            .map(|&(x, y)| DVec2::new(x, y) / 0.35)
            .collect()
    };
    let bed = smooth(&metres(&SLAT_BED), 6);
    // The slats, one every pitch along the bed from its front edge, each
    // turned to the curve where it lies, its face towards the sitter.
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
    let world = |p: DVec2| seat.right * p.x + DVec3::Y * p.y;
    let slat_ends = half_long + SLAT_OVERHANG;
    let frame_z = [-half_long, 0.0, half_long];
    let mut d = SLAT / 2.0;
    while d + SLAT / 2.0 <= length + 1e-6 {
        let (p, tangent) = at(d);
        // The tangent runs from the seat's front over to the back's top,
        // so its right is the sitter's side.
        let face = DVec2::new(tangent.y, -tangent.x);
        let (a, b) = (world(tangent), world(face));
        let middle = p + face * (SLAT_THICK / 2.0);
        add(
            &mut slats,
            crate::road_props::cuboid(
                seat.top + world(middle),
                [a, b, seat.way],
                [SLAT / 2.0, SLAT_THICK / 2.0, slat_ends],
            ),
        );
        // A carriage bolt's round head over each frame.
        for &z in &frame_z {
            let head = p + face * (SLAT_THICK + 0.002 / 0.35);
            add(
                &mut frames,
                crate::road_props::cuboid(
                    seat.top + world(head) + seat.way * z,
                    [a, b, seat.way],
                    [0.008 / 0.35, 0.003 / 0.35, 0.008 / 0.35],
                ),
            );
        }
        d += SLAT + SLAT_GAP;
    }
    // The frames: each line a cast member swept along it, smoothed. The
    // rail under the slats follows the bed just below it.
    let (cast_in, cast_across) = CASTING;
    // Its corners cut off at 45 degrees, eight sides: rounded enough to
    // shade as a casting, and light.
    let (hx, hy, c) = (cast_in / 2.0, cast_across / 2.0, CASTING_CORNER);
    let section = [
        (hx, -hy + c),
        (hx, hy - c),
        (hx - c, hy),
        (-hx + c, hy),
        (-hx, hy - c),
        (-hx, -hy + c),
        (-hx + c, -hy),
        (hx - c, -hy),
    ]
    .map(|(x, y)| DVec2::new(x, y));
    let rail: Vec<DVec2> = bed
        .windows(2)
        .map(|w| {
            let t = (w[1] - w[0]).normalize_or_zero();
            w[0] - DVec2::new(t.y, -t.x) * (cast_in / 2.0)
        })
        .chain(bed.last().copied())
        .collect();
    for (k, &z) in frame_z.iter().enumerate() {
        let end = k != 1;
        // The end frames stand just inside the slats' ends.
        let z = z - z.signum() * cast_across;
        let cast = |line: &[DVec2], frames: &mut Body| {
            let line: Vec<DVec3> = line.iter().map(|p| seat.at(p.x, p.y, z)).collect();
            let how = Sweep {
                up: seat.way,
                tile: 1.0,
                ..Sweep::default()
            };
            add(
                frames,
                profile::sweep(&section, &line, &how).unwrap_or_default(),
            );
        };
        cast(&rail, &mut frames);
        cast(&smooth(&metres(&BACK_LEG), 5), &mut frames);
        let front = if end {
            smooth(&metres(&ARM_AND_FRONT_LEG), 5)
        } else {
            // The middle frame has a plain front leg, no arm.
            smooth(&metres(&ARM_AND_FRONT_LEG[7..]), 5)
        };
        cast(&front, &mut frames);
        if end {
            cast(&smooth(&metres(&BRACE), 5), &mut frames);
        }
        // A flared foot under each leg.
        for foot in [ARM_AND_FRONT_LEG[12], BACK_LEG[4]] {
            let foot = DVec2::new(foot.0, 0.0) / 0.35;
            add(
                &mut frames,
                crate::road_props::cuboid(
                    seat.at(foot.x, 0.006 / 0.35, z),
                    [seat.right, DVec3::Y, -seat.way],
                    [0.045 / 0.35, 0.006 / 0.35, 0.03 / 0.35],
                ),
            );
        }
    }
    (slats, frames)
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
