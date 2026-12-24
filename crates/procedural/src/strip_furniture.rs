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
//! - **Benches** (`StripBenches`, in a paver strip): a backed bench of
//!   wooden slats on bent steel ends with round-bent armrests, facing the sidewalk, in every third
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

/// A bench: 1.8 m long, its seat 450 mm high and 450 mm deep, its back up
/// to 850 mm, its slats 90 mm wide and 30 mm thick, on two ends of bent
/// steel tube.
const BENCH_LONG: f64 = 1.8 / 0.35;
const SEAT_HEIGHT: f64 = 0.45 / 0.35;
const SEAT_DEEP: f64 = 0.45 / 0.35;
const BACK_TOP: f64 = 0.85 / 0.35;
const SLAT: f64 = 0.09 / 0.35;
const SLAT_THICK: f64 = 0.03 / 0.35;
const SLAT_GAP: f64 = 0.012 / 0.35;
/// The bent steel tube each end is made of: 40 mm in its own plane, 50 mm
/// along the bench (an armrest's width under the hand), corners rounded
/// 8 mm.
const FRAME_TUBE: (f64, f64) = (0.04 / 0.35, 0.05 / 0.35);
const FRAME_CORNER: f64 = 0.008 / 0.35;
/// The armrest's top (680 mm up), and the bend from the front leg into
/// it, round as a hand holds it.
const ARM_TOP: f64 = 0.68 / 0.35;
const ARM_BEND: f64 = 0.08 / 0.35;
/// How far the back leans from upright, as run over rise.
const BACK_LEAN: f64 = 0.22;

const SLAT_WOOD: Color3 = Color3::new(0.47, 0.32, 0.2);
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
/// seat's middle): its wooden slats, and its steel ends (each a tube bent
/// from the front foot into the armrest, one up the back, a rail and feet).
fn bench(seat: &Seat) -> (Body, Body) {
    let (mut slats, mut ends) = (Body::default(), Body::default());
    let half_long = BENCH_LONG / 2.0;
    let front = SEAT_DEEP / 2.0;
    let back = -SEAT_DEEP / 2.0;
    // A box from (x0, z0) to (x1, z1) seen from above, from y0 up to y1.
    let block = |(x0, x1): (f64, f64), (y0, y1): (f64, f64), (z0, z1): (f64, f64)| {
        seat.bar((x0, x1), (z0, z1), -y1, y1 - y0)
    };
    // The seat's slats, along the bench.
    let mut x = front;
    while x - SLAT > back - 1e-6 {
        add(
            &mut slats,
            block(
                (x - SLAT, x),
                (SEAT_HEIGHT - SLAT_THICK, SEAT_HEIGHT),
                (-half_long, half_long),
            ),
        );
        x -= SLAT + SLAT_GAP;
    }
    // The back's slats, leaning back from the seat's back edge.
    let lean = |height: f64| back - (height - SEAT_HEIGHT) * BACK_LEAN;
    let mut y = SEAT_HEIGHT + 0.08 / 0.35;
    while y + SLAT < BACK_TOP + 1e-6 {
        let at = lean(y + SLAT / 2.0);
        add(
            &mut slats,
            block(
                (at - SLAT_THICK, at),
                (y, y + SLAT),
                (-half_long, half_long),
            ),
        );
        y += SLAT + SLAT_GAP;
    }
    // Each end: two bent steel tubes, one from the front foot up into
    // the armrest and on back to the upright, one from the back foot up
    // and leaning back behind the back's slats; the rail under the seat
    // between them; and a foot plate under each leg.
    let (tube_in, tube_along) = FRAME_TUBE;
    let tube = profile::outline(&profile::Shape::Rectangle {
        center: DVec2::ZERO,
        size: DVec2::new(tube_in, tube_along),
        corner_radius: FRAME_CORNER,
        rotation: 0.0,
    });
    // The upright's middle at `height`, just behind the back's slats.
    let upright = |height: f64| lean(height) - SLAT_THICK - tube_in / 2.0;
    let leg_front = front - 0.03 / 0.35;
    let arm = ARM_TOP - tube_in / 2.0;
    let back_foot = upright(SEAT_HEIGHT) - 0.05 / 0.35;
    let rail = 0.05 / 0.35;
    for z in [-half_long + 0.15 / 0.35, half_long - 0.15 / 0.35] {
        let bent = |points: &[(f64, f64)], radius: f64| {
            let line: Vec<DVec3> = fillet(points, radius)
                .into_iter()
                .map(|p| seat.at(p.x, p.y, z))
                .collect();
            let how = Sweep {
                up: seat.way,
                tile: 1.0,
                ..Sweep::default()
            };
            profile::sweep(&tube, &line, &how).unwrap_or_default()
        };
        add(
            &mut ends,
            bent(
                &[
                    (leg_front + 0.02 / 0.35, 0.0),
                    (leg_front, arm),
                    // Up against the back's slats, which it's bolted to.
                    (lean(arm) + 0.002 / 0.35, arm),
                ],
                ARM_BEND,
            ),
        );
        add(
            &mut ends,
            bent(
                &[
                    (back_foot, 0.0),
                    (upright(SEAT_HEIGHT), SEAT_HEIGHT - SLAT_THICK),
                    (upright(BACK_TOP), BACK_TOP),
                ],
                0.12 / 0.35,
            ),
        );
        let z = (z - tube_along / 2.0, z + tube_along / 2.0);
        add(
            &mut ends,
            block(
                (back_foot, leg_front),
                (SEAT_HEIGHT - SLAT_THICK - rail, SEAT_HEIGHT - SLAT_THICK),
                (z.0 + 0.005 / 0.35, z.1 - 0.005 / 0.35),
            ),
        );
        for x in [leg_front + 0.02 / 0.35, back_foot] {
            add(
                &mut ends,
                block(
                    (x - 0.05 / 0.35, x + 0.05 / 0.35),
                    (0.0, 0.01 / 0.35),
                    (z.0 - 0.02 / 0.35, z.1 + 0.02 / 0.35),
                ),
            );
        }
    }
    (slats, ends)
}

/// `points` with each corner bent round an arc of `radius` (less where
/// a stretch is too short), in steps small enough that a tube swept along
/// it is shaded smooth round the bend.
fn fillet(points: &[(f64, f64)], radius: f64) -> Vec<DVec2> {
    const STEPS: usize = 12;
    let points: Vec<DVec2> = points.iter().map(|&(x, y)| DVec2::new(x, y)).collect();
    let mut out = Vec::with_capacity(points.len() * (STEPS + 1));
    for (k, &corner) in points.iter().enumerate() {
        if k == 0 || k + 1 == points.len() {
            out.push(corner);
            continue;
        }
        let (before, after) = (points[k - 1], points[k + 1]);
        let (d0, d1) = ((corner - before).normalize(), (after - corner).normalize());
        let turn = d0.angle_to(d1);
        if turn.abs() < 1e-3 {
            out.push(corner);
            continue;
        }
        let half = (turn.abs() / 2.0).tan();
        let back = (radius * half)
            .min(corner.distance(before) / 2.0)
            .min(corner.distance(after) / 2.0);
        let (start, end) = (corner - d0 * back, corner + d1 * back);
        // A quadratic Bezier from the bend's start to its end, its control
        // at the corner: close to the arc and tangent to both stretches.
        for i in 0..=STEPS {
            let t = i as f64 / STEPS as f64;
            out.push(start * (1.0 - t) * (1.0 - t) + corner * 2.0 * t * (1.0 - t) + end * t * t);
        }
    }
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
