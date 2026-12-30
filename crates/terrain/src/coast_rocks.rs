//! Rock blocks for a shaped cliff (`coast::Shore::Cliff`): its face built
//! from columns of two to four blocks, each its box cut by flat planes
//! (leaning fronts, slanted beds, cut corners, split slabs), stepping out
//! and back in groups with bays and buttresses, a dark wet band of low
//! blocks along the waterline and rubble piled at its foot, and the soil
//! laid over the top blocks to a ragged edge. A heightfield has one
//! height a point, so its face is only as sharp as its sample grid and
//! smooth between; blocks give it flat faces, sharp corners and clefts.
//! Their meshes are the caller's (`procedural::cliff_face`).

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::Placement;
use crate::coast::{Coast, CoastPlan, Shore};
use axcenity_core::{SampleRect, TerrainData};

/// The least a cliff stands over the water where blocks go on it: its
/// ends come down to the water, and a block there would stand on the
/// beach.
pub const LEAST_RISE: f32 = 4.0;
/// How far landward of a face's steepest point (in half units) its crest
/// is looked for.
const CREST_REACH: usize = 50;
/// How far the soil is laid over a top block's top, in units.
pub const SOIL_OVER: f32 = 0.4;
/// How far apart the tops of a run of top blocks along a cliff may be:
/// the soil lies at one level over a run (over its highest), so the
/// caller can make it one model, whose box grass keeps off
/// (`procedural::obstacles`) without its soil being under the box.
pub const TOP_RUN: f32 = 1.5;
/// A top block's [`CoastRock::soil`] when it is left bare (no soil laid
/// over it).
pub const BARE: f32 = f32::NEG_INFINITY;
/// How far under a top block's top the ground is cut in front of the
/// soil's edge, so the rock shows there.
const SOIL_CUT: f32 = 0.6;
/// How far behind and beside the top blocks the laid soil eases back up
/// to the land, in units.
const SOIL_EASE: f32 = 6.0;
/// The slope (rise over run) of the soil eased out from a top block.
const SOIL_SLOPE: f32 = 0.35;

/// The tint over a wet block's colour: the band along the waterline.
pub const WET: [f32; 3] = [0.42, 0.4, 0.39];

/// What part of a cliff a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RockPlace {
    /// The top of a column: the soil is laid over it.
    Top,
    /// A block under it, further down the column.
    Lower,
    /// The foot of a fin along the waterline: wet, dark.
    Foot,
    /// A thin slab peeling off the face.
    Slab,
    /// A fallen piece at the foot, partly in the water.
    Rubble,
    /// A stone of a scree slope, sunk into it: drawn, but not collided
    /// with (the ground under it is the slope: a piece each for the
    /// hundreds on a slope would be too many).
    Talus,
    /// Not a rock: where the ground in front of a fin is a slope of scree
    /// running out into a strip of gravel beach, its box from the fin's
    /// front (its back) out over the water, as high as the scree stands
    /// against the face (see [`scree_height`]). Not drawn; [`lay_soil`]
    /// shapes the ground to it.
    Scree,
}

/// How far a scree slope runs out from the face for each unit it stands
/// against it: about 35 degrees, the slope loose stone comes to rest at.
const SCREE_RUN: f32 = 1.4;
/// How much of a scree slope its stones cover, about.
const SCREE_COVER: f32 = 0.75;
/// The most stones on one fin's slope (each about 20 triangles: 90 cost
/// 27,000 over a 52 m cliff, more than its whole face).
const SCREE_STONES: usize = 44;
/// How far over the water a scree slope runs out to, and its beach lies.
const SCREE_FOOT: f32 = 0.6;
/// The rise over the water a fin needs for scree at its foot.
const SCREE_LEAST_RISE: f32 = 12.0;
/// How far round a cliff's foot (past its wet band's box), and how high
/// over the water, the ground is painted with its gravel.
const FOOT_PAINT_REACH: f32 = 4.0;
const FOOT_PAINT_HIGH: f32 = 2.5;

/// The ground's height at `at` (world X, Z) on the scree `rock`
/// ([`RockPlace::Scree`]) describes, if within it: one straight slope
/// from the face (a mound, it read as earth heaped up), then the beach,
/// then down into the water, and down at its sides.
pub fn scree_height(rock: &CoastRock, at: Vec2) -> Option<f32> {
    if rock.place != RockPlace::Scree {
        return None;
    }
    let d = at - Vec2::new(rock.middle.x, rock.middle.z);
    let across = rock.facing.perp().dot(d).abs() - rock.size.x * 0.5;
    // From the face out.
    let out = rock.facing.dot(d) + rock.size.z * 0.5;
    if across > 0.0 || out < 0.0 || out > rock.size.z {
        return None;
    }
    let water = rock.middle.y - rock.size.y * 0.5;
    let high = rock.size.y;
    let slope = high * SCREE_RUN;
    let beach = rock.size.z - slope - 2.0;
    let y = if out <= slope {
        water + SCREE_FOOT + (high - SCREE_FOOT) * (1.0 - out / slope)
    } else if out <= slope + beach {
        water + SCREE_FOOT - (out - slope) * 0.05
    } else {
        water + SCREE_FOOT - beach * 0.05 - (out - slope - beach) * 0.8
    };
    let side = smoothstep(-across / 2.5);
    Some(water - 1.0 + (y - water + 1.0) * side)
}

/// A flat cut through a rock's box, in its own space (its middle at 0,
/// its -Z toward the water): what lies past it (`normal · p > offset`) is
/// taken off. A rock is its box cut by its cuts: flat faces, sharp edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub normal: Vec3,
    pub offset: f32,
}

/// A rock to stand on a shaped cliff.
#[derive(Clone, Debug, PartialEq)]
pub struct CoastRock {
    pub place: RockPlace,
    /// The middle of its box (world).
    pub middle: Vec3,
    /// Flat, toward the water (unit, world X and Z).
    pub facing: Vec2,
    /// How far it's turned about its up beyond facing the water, in
    /// degrees.
    pub turn: f32,
    /// How far it leans out toward the water, in degrees (under 0 back
    /// into the cliff).
    pub lean: f32,
    /// How far it leans to one side, in degrees.
    pub roll: f32,
    /// Its box: across (along the cliff), up and deep (toward the water).
    pub size: Vec3,
    /// The flat cuts that shape it out of its box.
    pub cuts: Vec<Cut>,
    /// World Y of the soil laid over it: a top block's is the same along
    /// a run of them ([`TOP_RUN`]), or [`BARE`]; the rest's, their own
    /// top.
    pub soil: f32,
    /// Its colour, one of [`STONES`].
    pub stone: usize,
}

impl CoastRock {
    /// Its Orientation, in degrees (about Y, then X, then Z, as parts
    /// are): its -Z toward the water (before its `turn`), leaned and
    /// rolled.
    pub fn orientation(&self) -> Vec3 {
        let yaw = (-self.facing.x).atan2(-self.facing.y).to_degrees();
        Vec3::new(-self.lean, yaw + self.turn, self.roll)
    }

    /// The top of its box (world Y), ignoring its lean.
    pub fn top(&self) -> f32 {
        self.middle.y + self.size.y * 0.5
    }

    /// Its turn, as a part's Orientation is applied.
    pub fn rotation(&self) -> Quat {
        let o = self.orientation();
        Quat::from_euler(
            EulerRot::YXZ,
            o.y.to_radians(),
            o.x.to_radians(),
            o.z.to_radians(),
        )
    }

    /// Whether `p` (world) lies inside it: in its box and on the near side
    /// of all its cuts. Never in a scree slope ([`RockPlace::Scree`]),
    /// which is no rock: its box held the ledges and plants over it.
    pub fn holds(&self, p: Vec3) -> bool {
        if self.place == RockPlace::Scree {
            return false;
        }
        let local = self.rotation().inverse() * (p - self.middle);
        (local.abs() - self.size * 0.5).max_element() <= 0.0
            && self
                .cuts
                .iter()
                .all(|cut| cut.normal.dot(local) <= cut.offset)
    }
}

/// A number from 0 to 1 for `n` and `seed`, the same every run.
pub(crate) fn hash(n: f32, seed: f32) -> f32 {
    let h = (n * 12.9898 + seed * 78.233).sin() * 43_758.547;
    h - h.floor()
}

fn lerp(range: [f32; 2], t: f32) -> f32 {
    range[0] + (range[1] - range[0]) * t
}

/// The colours of the cliff's one stone (linear, over its texture): grey,
/// pale buff, ochre and rust, then the wet band's dark, then the
/// weathered tops'. (Grey to a pale tan until 2026-12-29: beside the
/// photographs the cliff read as one grey.)
pub const STONES: [[f32; 3]; 6] = [
    [0.66, 0.67, 0.7],
    [0.92, 0.85, 0.72],
    [0.98, 0.8, 0.55],
    [0.8, 0.6, 0.42],
    WET,
    WEATHERED,
];
/// The wet band's colour in [`STONES`].
pub const WET_STONE: usize = 4;
/// The colour in [`STONES`] of a face looking up (a bare top, a ledge,
/// the strip under the soil's edge): darkened by weather and lichen. As
/// pale as the face, a bare top beside the soil read as bare rock poured
/// flat (2026-12-29).
pub const TOP_STONE: usize = 5;
/// A face looking up's colour over the stone's texture.
pub const WEATHERED: [f32; 3] = [0.38, 0.37, 0.31];

/// The dry stone for `warmth` (0 grey, through buff and ochre, to 1 rust).
fn stone_of(warmth: f32) -> usize {
    ((warmth.clamp(0.0, 1.0) * (WET_STONE - 1) as f32).round() as usize).min(WET_STONE - 1)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A fallen piece's cuts at `size`: six to eight at random, so it's a
/// broken lump with flat faces.
fn rubble_cuts(size: Vec3, r: &impl Fn(f32) -> f32) -> Vec<Cut> {
    let h = size * 0.5;
    (0..7)
        .map(|i| {
            let i = i as f32;
            let normal = Vec3::new(r(5.0 + i) - 0.5, r(5.3 + i) - 0.5, r(5.6 + i) - 0.5)
                .normalize_or(Vec3::Y);
            let reach = (normal.abs() * h).element_sum();
            Cut {
                normal,
                offset: reach * lerp([0.55, 0.85], r(5.9 + i)),
            }
        })
        .collect()
}

/// Where on `curve` (its points `alongs` from its start) `along` is, and
/// the way it runs there.
fn point_at(curve: &[Vec2], alongs: &[f32], along: f32) -> (Vec2, Vec2) {
    let i = alongs
        .partition_point(|&a| a <= along)
        .clamp(1, curve.len() - 1);
    let (a, b) = (curve[i - 1], curve[i]);
    let span = (alongs[i] - alongs[i - 1]).max(1e-6);
    let t = ((along - alongs[i - 1]) / span).clamp(0.0, 1.0);
    (a + (b - a) * t, (b - a).normalize_or_zero())
}

/// A flat cut in world space: what lies past it (`normal · p > offset`)
/// is taken off. A fin's cuts are worked out in the world, so two fins
/// can share one (a joint between them) and the pieces of one fin its
/// front; [`Plane::to_rock`] puts one in a rock's own frame.
#[derive(Clone, Copy, Debug)]
struct Plane {
    normal: Vec3,
    offset: f32,
}

impl Plane {
    /// The plane with `normal` (made unit) through `point`, taking off
    /// `depth` more beyond it.
    fn through(normal: Vec3, point: Vec3, depth: f32) -> Plane {
        let normal = normal.normalize();
        Plane {
            normal,
            offset: normal.dot(point) - depth,
        }
    }

    /// The other side of it: what lies before it is taken off instead.
    fn flipped(self) -> Plane {
        Plane {
            normal: -self.normal,
            offset: -self.offset,
        }
    }

    /// It moved `by` further out along its normal.
    fn moved(self, by: f32) -> Plane {
        Plane {
            normal: self.normal,
            offset: self.offset + by,
        }
    }

    /// It as a [`Cut`] of a rock standing at `middle`, facing `facing`,
    /// not turned, leaned or rolled (its X `facing` turned a quarter
    /// right, its Z away from the water).
    fn to_rock(self, middle: Vec3, facing: Vec2) -> Cut {
        let x = Vec2::new(-facing.y, facing.x);
        let z = -facing;
        let n = self.normal;
        let flat = Vec2::new(n.x, n.z);
        Cut {
            normal: Vec3::new(flat.dot(x), n.y, flat.dot(z)),
            offset: self.offset - n.dot(middle),
        }
    }
}

/// `v` turned by `degrees` (counter-clockwise seen from above with X
/// right and Z down: the way [`Vec2::perp`] turns).
fn turned(v: Vec2, degrees: f32) -> Vec2 {
    Vec2::from_angle(degrees.to_radians()).rotate(v)
}

/// A horizontal direction (world X and Z) as a world vector.
fn flat3(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}

/// A front's normal: out toward `facing`, leaning back `dip` degrees
/// from upright as it rises.
fn dipping(facing: Vec2, dip: f32) -> Vec3 {
    let (sin, cos) = dip.to_radians().sin_cos();
    Vec3::new(facing.x * cos, sin, facing.y * cos)
}

/// The ground across a cliff at one point along it, as shaped.
struct Section {
    at: Vec2,
    landward: Vec2,
    /// (Landward of the line, height), from out in the water inland,
    /// every half unit.
    profile: Vec<(f32, f32)>,
    /// The last sample of its face, up from its steepest point.
    last: usize,
    /// Just under where its land comes within a unit of its crest.
    top: f32,
}

impl Section {
    /// Where its face stands at height `y`, landward of the line.
    fn face_at(&self, y: f32) -> f32 {
        self.profile[..=self.last + 1]
            .iter()
            .rev()
            .find(|&&(_, h)| h <= y)
            .map_or(0.0, |&(s, _)| s)
    }

    /// The point `s` landward of the line at height `y`.
    fn place(&self, s: f32, y: f32) -> Vec3 {
        let p = self.at + self.landward * s;
        Vec3::new(p.x, y, p.y)
    }
}

/// What a fin is in the cliff's rhythm: one of a group of narrow ones, a
/// wide buttress standing forward, a deep gully, or a plain one between.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fin {
    Narrow,
    Buttress,
    Gully,
    Plain,
}

impl Fin {
    /// Its width and how far it is set back (forward when less than 0),
    /// in units on a cliff [`FULL_RISE`] high, picked by `a` and `b` (0 to
    /// 1): narrow ones 1 to 2 m, a buttress 4 to 6 m, a gully 1 to 2 m and
    /// 2 to 3 m deep.
    fn shape(self, a: f32, b: f32, c: f32) -> (f32, f32) {
        match self {
            Fin::Narrow => (
                lerp([2.5, 6.0], a),
                if c < 0.5 {
                    lerp([0.0, 0.6], b)
                } else {
                    lerp([1.0, 2.5], b)
                },
            ),
            Fin::Buttress => (lerp([11.0, 17.0], a), -lerp([1.0, 2.5], b)),
            Fin::Gully => (lerp([3.0, 6.0], a), lerp([5.0, 9.0], b)),
            Fin::Plain => (lerp([6.0, 10.0], a), lerp([0.3, 2.0], b)),
        }
    }

    /// How much lower its top stands than the land's edge, in units, by
    /// `a` (0 to 1): a gully's lowest, a buttress's not at all.
    fn drop(self, a: f32) -> f32 {
        match self {
            Fin::Narrow => a * 1.2,
            Fin::Buttress => 0.0,
            Fin::Gully => 0.8 + a,
            Fin::Plain => a * 0.6,
        }
    }
}

/// The next stretch of the cliff's rhythm, by `r`: a group of two to four
/// narrow fins, then maybe a gully, maybe a buttress, maybe a plain fin.
/// Last first (taken from the end).
fn rhythm(r: impl Fn(f32) -> f32) -> Vec<Fin> {
    let mut fins = vec![Fin::Narrow; 2 + (r(0.1) * 2.99) as usize];
    if r(0.2) < 0.45 {
        fins.push(Fin::Gully);
    }
    if r(0.3) < 0.35 {
        fins.push(Fin::Buttress);
    }
    if r(0.4) < 0.3 {
        fins.push(Fin::Plain);
    }
    fins.reverse();
    fins
}

/// How narrow a recess is turfed over across its top, in units (1 m): a
/// walker fell down one.
const TURFED_RECESS: f32 = 3.4;
/// A gully narrower than this, about 1.5 m, is bridged at the top too
/// (a stone wedged in its head): a wider one is an open notch in the rim.
const TURFED_GULLY: f32 = 4.4;
/// The share of fins whose front is broken off a little under its top,
/// the rest of it standing out under the break (a ledge high up).
const HIGH_BREAK_SHARE: f32 = 0.18;
/// The rise over the water at which fins are their full size; lower
/// cliffs' are smaller, to [`LEAST_SCALE`] of it.
const FULL_RISE: f32 = 34.0;
const LEAST_SCALE: f32 = 0.45;
/// The share of fins with a corner cut off at one of the cliff's joint
/// angles, each side.
const FACET_SHARE: f32 = 0.45;
/// The share of fins broken across part way up, the piece under the
/// break standing out a little (a ledge).
const BREAK_SHARE: f32 = 0.2;
/// The share of fins with a thin slab peeling off the face at one edge.
const SLAB_SHARE: f32 = 0.35;

/// The rocks to build the face of the cliff `coast` shaped as `planned`
/// into `data` (as shaped) from: one rock face along it, cut in plan into
/// fins standing out and recesses set back (of uneven width and depth,
/// each fin its whole height, sharing its vertical joints with its
/// neighbours, so there is no gap between them), every front leaning
/// back a little and cut at one of the cliff's few joint angles (big flat
/// faces meeting at sharp edges), chipped along its edges, a thin slab
/// peeling off it here and there and a few short breaks across it; a dark
/// wet band along the waterline, and loose blocks only at the foot (slabs
/// fallen on a strip of beach, rubble piled in places). Sized by how high
/// the cliff stands there. None for a beach or a quay, or where the
/// cliff stands under [`LEAST_RISE`] over the water. The same every time
/// for the same cliff. [`lay_soil`] clears the ground from in front of it.
pub fn cliff_rocks(
    data: &TerrainData,
    placement: &Placement,
    coast: &Coast,
    planned: &CoastPlan,
) -> Vec<CoastRock> {
    let curve = &planned.curve;
    if coast.shore != Shore::Cliff || curve.len() < 2 {
        return Vec::new();
    }
    let mut alongs = vec![0.0];
    for pair in curve.windows(2) {
        alongs.push(alongs.last().unwrap() + pair[0].distance(pair[1]));
    }
    let length = *alongs.last().unwrap();
    let to_land = if planned.water_left { -1.0 } else { 1.0 };
    let (inland, out) = coast.band();
    let water = coast.water;
    let section = |along: f32| -> Option<Section> {
        let (at, runs) = point_at(curve, &alongs, along);
        let landward = runs.perp() * to_land;
        // Across its band, from out in the water (a cliff's face is built
        // out past its line) to its inland end.
        let profile: Vec<(f32, f32)> = (-(out * 2.0) as i32 - 4..=(inland * 2.0) as i32)
            .filter_map(|i| {
                let s = i as f32 * 0.5;
                let p = at + landward * s;
                placement.ground_y(data, p.x, p.y).map(|y| (s, y))
            })
            .collect();
        let slopes: Vec<f32> = profile
            .windows(2)
            .map(|p| (p[1].1 - p[0].1) / (p[1].0 - p[0].0))
            .collect();
        // Its face: the steepest rise above the water (the dug sea floor
        // is steep too), then on up while it stays steep, to its shoulder
        // (not a hill further inland).
        let steepest = (0..slopes.len())
            .filter(|&i| profile[i].1 > water + 2.0)
            .max_by(|&a, &b| slopes[a].total_cmp(&slopes[b]))
            .filter(|&i| slopes[i] >= 1.0)?;
        // Its top: where the land first comes within a unit of its crest
        // (the highest ground within `CREST_REACH` landward), past any
        // ledge part way up its face.
        let reach = (steepest + CREST_REACH).min(profile.len() - 1);
        let crest = profile[steepest..=reach]
            .iter()
            .map(|&(_, y)| y)
            .fold(f32::MIN, f32::max);
        let last = (steepest..reach)
            .find(|&i| profile[i + 1].1 >= crest - 1.0)
            .unwrap_or(steepest);
        // (A unit under its crest, not the ground there: steadier along
        // it, so the fins' tops run level for longer.)
        let top = profile[last + 1].1.min(crest - 1.0);
        Some(Section {
            at,
            landward,
            profile,
            last,
            top,
        })
    };
    let mut rocks = Vec::new();
    // Its own seed (from where it starts), and where its buttresses stand:
    // one on a short cliff, two on a long one.
    let seed = hash(curve[0].x * 0.37 + curve[0].y * 0.71, 3.3);
    let half = (coast.height * 0.6).max(4.0);
    let buttresses: Vec<(f32, f32)> = if length > half * 12.0 {
        vec![
            (length * lerp([0.2, 0.4], hash(seed, 1.1)), half),
            (length * lerp([0.6, 0.8], hash(seed, 2.2)), half * 0.8),
        ]
    } else if length > half * 5.0 {
        vec![(length * lerp([0.35, 0.65], hash(seed, 1.1)), half)]
    } else {
        Vec::new()
    };
    // Its joints, the same all along it, as a jointed rock breaks: the
    // turns of its vertical joints from square across the face, the
    // strikes its corner facets are cut at and the dips its fronts lean
    // back by. A few fixed angles, so its big flat faces meet at sharp
    // edges.
    let joint_turns = [
        0.0,
        lerp([3.0, 6.0], hash(seed, 4.1)),
        -lerp([3.0, 6.0], hash(seed, 4.2)),
    ];
    let strikes = [
        lerp([22.0, 32.0], hash(seed, 4.3)),
        lerp([34.0, 46.0], hash(seed, 4.4)),
    ];
    let dips = [
        lerp([2.0, 4.0], hash(seed, 4.5)),
        lerp([6.0, 9.0], hash(seed, 4.6)),
    ];
    // A joint across the face at `along` (vertical, a little off square):
    // what lies past it, along the cliff, is past it.
    let joint = |along: f32, t: f32| {
        let (p, runs) = point_at(curve, &alongs, along);
        let n = turned(runs, joint_turns[((t * 3.0) as usize).min(2)]);
        Plane::through(flat3(n), Vec3::new(p.x, 0.0, p.y), 0.0)
    };
    // The joint the last fin ended on, shared by the next.
    let mut shared: Option<Plane> = None;
    // Where the last fin's front met its top, to bridge a narrow fin
    // standing behind it.
    let mut last_front: Option<Vec3> = None;
    // The fins still to come in the stretch of its rhythm under way.
    let mut coming: Vec<Fin> = Vec::new();
    let mut along = 1.5;
    let mut k = 0.0;
    while along < length - 1.5 {
        k += 1.0;
        let r = |salt: f32| hash(k + salt, 5.3);
        let Some(probe) = section(along + 1.0) else {
            along += 3.0;
            shared = None;
            last_front = None;
            continue;
        };
        let scale = ((probe.top - water) / FULL_RISE).clamp(LEAST_SCALE, 1.0);
        if coming.is_empty() {
            coming = rhythm(|salt| hash(k * 7.0 + salt, 8.1));
        }
        let kind = coming.pop().unwrap_or(Fin::Plain);
        let (wide, set_back) = kind.shape(r(0.1), r(0.31), r(0.3));
        let wide = (wide * scale).max(2.0).min(length - 1.0 - along);
        if wide < 1.5 {
            break;
        }
        let Some(mid) = section(along + wide * 0.5) else {
            along += wide;
            shared = None;
            last_front = None;
            continue;
        };
        let rise = mid.top - water;
        if rise < LEAST_RISE {
            along += wide;
            shared = None;
            last_front = None;
            continue;
        }
        let ends: Vec<Section> = [0.1, 0.9]
            .into_iter()
            .filter_map(|t| section(along + wide * t))
            .collect();
        let (_, runs) = point_at(curve, &alongs, along + wide * 0.5);
        // Where its top falls away fast (toward a cliff's ends), a plain
        // fin: set back or with a slab, one stood as a lone pillar.
        let falling = ends
            .iter()
            .any(|sec| (sec.top - mid.top).abs() > 2.0 * TOP_RUN);
        let facing = -mid.landward;
        let (runs3, facing3) = (flat3(runs), flat3(facing));
        // Its outline: groups of fins standing out together, with bays
        // between them where the tops come down a little, and one or two
        // buttresses well forward.
        let at = along + wide * 0.5;
        let slow = at / (rise * 2.2).max(6.0);
        let outline = 0.6 * (slow + seed * 3.1).sin() + 0.4 * (slow * 2.3 + seed * 7.7).sin();
        let buttress = buttresses
            .iter()
            .map(|&(at_b, half)| 1.0 - smoothstep(((at - at_b).abs() - half * 0.6) / (half * 0.4)))
            .fold(0.0f32, f32::max);
        let bay = (-outline).max(0.0) * (1.0 - buttress);
        let warmth = 0.5
            + 0.35 * (at / (rise * 1.3).max(5.0) + seed * 5.3).sin()
            + 0.15 * (at / (rise * 0.45).max(2.0) + seed).sin();
        // From fin to fin it changes (a little, it was one colour along
        // a stretch), drifting along the cliff with the slow waves.
        let stone = stone_of(warmth + (r(1.1) - 0.5) * 0.5);
        // All nearly level along the top (the soil over them is walked
        // on: a bay's fins a unit lower stood two under their
        // neighbours' soil, a step that stopped a walker).
        let upper = mid.top
            - (0.4 + r(0.4) * 0.2).min(rise * 0.1)
            - bay * 0.5
            - if falling {
                0.0
            } else {
                kind.drop(r(0.41)) * scale
            };
        let bottom = water - 1.0;
        let dip = dips[usize::from(r(0.2) < 0.4)] + (r(0.21) - 0.5);
        let tan = dip.to_radians().tan();
        // Its front at the water: out in front of the ground's face at
        // every height across it, leaning back as it rises, then out in
        // its group, or set back into a recess (the ground in front of a
        // recess is cleared, `lay_soil`).
        let project =
            |sec: &Section, s: f32| (sec.at + sec.landward * s - mid.at).dot(mid.landward);
        let mut envelope = f32::MAX;
        for sec in ends.iter().chain([&mid]) {
            let mut y = water;
            while y <= upper {
                envelope = envelope.min(project(sec, sec.face_at(y)) - (y - water) * tan);
                y += 1.0;
            }
        }
        let step = (outline.max(0.0) * 0.08 + buttress * 0.2) * rise;
        let recess = if falling { 0.0 } else { set_back * scale };
        let s0 = envelope - 0.3 - step + recess;
        let front_at = |y: f32| s0 + (y - water) * tan;
        let back = ends
            .iter()
            .chain([&mid])
            .map(|sec| project(sec, sec.face_at(upper)))
            .fold(f32::MIN, f32::max)
            .max(front_at(upper) + rise * 0.2)
            + 3.0;
        // Its planes: the joints either side, shared with its neighbours,
        // its front, and what is cut off its front.
        let left = shared
            .take()
            .unwrap_or_else(|| joint(along, r(0.5)))
            .flipped();
        let right = joint(along + wide, r(0.6));
        shared = Some(right);
        let face_turn = (r(0.65) - 0.5) * 4.0;
        let mut face = vec![Plane::through(
            dipping(turned(facing, face_turn), dip),
            mid.place(s0, water),
            0.0,
        )];
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let i = i as f32;
            let edge = |y: f32| mid.place(front_at(y), y) + runs3 * (side * wide * 0.5);
            // (Not on a narrow fin: cut back at a strike, its front went
            // back into a slot a walker fell down, 2026-12-29.)
            if wide > 6.0 * scale && r(0.7 + i) < FACET_SHARE {
                // A corner off at one of its strikes, from part way along
                // its front out to the joint.
                let strike = strikes[usize::from(r(0.72 + i) < 0.5)].to_radians();
                let normal = facing * strike.cos() + runs * (side * strike.sin());
                // Running out at its top: cut back to the top, it was a
                // notch in the rim beside a fin standing out, a slot a
                // walker fell into (2026-12-29).
                let from_side = wide * lerp([0.12, 0.3], r(0.74 + i));
                let start = mid.place(s0, water) + runs3 * (side * (wide * 0.5 - from_side));
                let top = edge(upper);
                let line = Vec3::new(-normal.y, 0.0, normal.x);
                let mut cut = (top - start).cross(line).normalize();
                if cut.dot(flat3(normal)) < 0.0 {
                    cut = -cut;
                }
                face.push(Plane::through(cut, top, 0.0));
            } else if r(0.78 + i) < 0.75 {
                // Its edge chipped, deep at its top or its foot and
                // tapering away.
                let (big, small) = (
                    lerp([0.5, 1.7], r(0.8 + i)) * scale,
                    lerp([0.0, 0.4], r(0.82 + i)) * scale,
                );
                let (c_top, c_bottom) = if r(0.84 + i) < 0.5 {
                    (big, small)
                } else {
                    (small, big)
                };
                let out = (facing + runs * side).normalize();
                let a = edge(upper) - flat3(out) * c_top;
                let b = edge(bottom) - flat3(out) * c_bottom;
                let along_edge = Vec3::new(-out.y, 0.0, out.x);
                let mut normal = (a - b).cross(along_edge).normalize();
                if normal.dot(flat3(out)) < 0.0 {
                    normal = -normal;
                }
                face.push(Plane::through(normal, a, 0.0));
            }
        }
        // Chips off its top edge (big enough to see from the sea), each
        // deepest at a corner and running out along the edge. One plane
        // can't run out both ways: one tilted along the edge from the
        // middle cut ever deeper toward the corner, taking a slope off the
        // whole side of the top that a character slid down (2026-12-29).
        let mut chips = Vec::new();
        for j in 0..2 + (r(0.9) * 2.99) as usize {
            let j = j as f32;
            let side = if (j as usize) < 2 {
                j * 2.0 - 1.0
            } else if r(1.0 + j) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let depth = lerp([0.3, 1.5], r(1.1 + j)) * scale;
            let runs_out = lerp([0.25, 0.6], r(1.2 + j)) * wide;
            let toward = side * (depth / runs_out).min(0.8);
            let normal = facing3 * 0.7 + Vec3::Y * 0.7 + runs3 * toward;
            chips.push(Plane::through(
                normal,
                mid.place(front_at(upper), upper) + runs3 * (side * wide * 0.5),
                depth,
            ));
        }
        // A rock of the fin between heights `low` and `high`, its front
        // `out` further out: its box round it, its cuts the fin's. Its box
        // reaches well past its joints, which cut it (turned a little off
        // square, and further where the coast bends: a box short of one
        // left a slot between two fins that held a walker).
        let overlap = 1.0 + (back - front_at(bottom)) * 0.35;
        let piece = |place: RockPlace,
                     low: f32,
                     high: f32,
                     out: f32,
                     planes: &[Plane],
                     stone: usize|
         -> CoastRock {
            let front = front_at(low) - out;
            let size = Vec3::new(wide + overlap * 2.0, high - low, back - front);
            let middle = mid.place(front + size.z * 0.5, (low + high) * 0.5);
            CoastRock {
                place,
                middle,
                facing,
                turn: 0.0,
                lean: 0.0,
                roll: 0.0,
                size,
                cuts: planes
                    .iter()
                    .map(|plane| plane.to_rock(middle, facing))
                    .collect(),
                soil: 0.0,
                stone,
            }
        };
        let sides = [left, right];
        let level = |y: f32| Plane::through(Vec3::Y, Vec3::new(0.0, y, 0.0), 0.0);
        // The wet band: its own piece under the rest, its front the same
        // (only its colour shows), its top at its own height.
        let wet_top = water + lerp([0.8, 2.0], r(1.5)) * scale.max(0.6);
        // Broken across part way up now and then, the piece under the
        // break standing out a little: a short ledge.
        let broken = if rise > 10.0 && !falling && r(1.6) < BREAK_SHARE {
            Some((
                water + rise * lerp([0.3, 0.65], r(1.7)),
                lerp([0.6, 2.0], r(1.8)) * scale,
            ))
        } else if rise > 10.0 && !falling && kind != Fin::Gully && r(1.65) < HIGH_BREAK_SHARE {
            // Broken off near its top: the top steps back, the rest stands
            // out under it.
            Some((
                upper - lerp([2.5, 6.0], r(1.7)) * scale,
                lerp([1.5, 3.5], r(1.8)) * scale,
            ))
        } else {
            None
        };
        let ledge = broken.map_or(0.0, |(_, out)| out);
        let moved = |by: f32| face.iter().map(move |p| p.moved(by));
        let wet: Vec<Plane> = sides
            .iter()
            .copied()
            .chain(moved(ledge))
            .chain([level(wet_top - 0.03)])
            .collect();
        rocks.push(piece(
            RockPlace::Foot,
            bottom,
            wet_top,
            ledge,
            &wet,
            WET_STONE,
        ));
        let upper_from = match broken {
            Some((at_y, out)) => {
                let slant = (r(1.9) - 0.5) * 0.12;
                let crack = Plane::through(
                    Vec3::Y + runs3 * slant,
                    mid.place(front_at(at_y), at_y),
                    0.0,
                );
                let lower: Vec<Plane> = sides
                    .iter()
                    .copied()
                    .chain(moved(out))
                    .chain([crack.moved(-0.04), level(wet_top + 0.03).flipped()])
                    .collect();
                rocks.push(piece(
                    RockPlace::Lower,
                    wet_top,
                    at_y + 0.5,
                    out,
                    &lower,
                    stone,
                ));
                Some(crack.moved(0.04).flipped())
            }
            None => None,
        };
        let low = broken.map_or(wet_top, |(at_y, _)| at_y - 0.5);
        let top_planes: Vec<Plane> = sides
            .iter()
            .copied()
            .chain(face.iter().copied())
            .chain(chips)
            .chain([upper_from.unwrap_or_else(|| level(wet_top + 0.03).flipped())])
            .collect();
        rocks.push(piece(RockPlace::Top, low, upper, 0.0, &top_planes, stone));
        // A narrow recess turfed over at the top (a stone wedged across
        // it, the soil over that): a walker fell down an open one.
        // (And a narrow gully: one 1 m across was open at the rim, a
        // walker fell down it, 2026-12-29.)
        let bridged = if kind == Fin::Gully {
            TURFED_GULLY
        } else {
            TURFED_RECESS
        };
        // (Or a narrow fin whose top stands behind the last one's, as a
        // slot between that and a fin forward again past it: one at a
        // cliff's end was a slot a walker fell into, 2026-12-29.)
        let top_front = mid.place(front_at(upper), upper);
        let behind = last_front.map_or(0.0, |p| (p - top_front).dot(facing3));
        last_front = Some(top_front);
        // How wide it is there, at its front: its side joints splay, so
        // one 1 m across at its front was half as wide again behind.
        let across: f32 = sides
            .iter()
            .map(|side| side.offset - side.normal.dot(top_front))
            .sum();
        let out = if recess > 0.8 && across < bridged {
            recess
        } else if behind > 0.8 && across < TURFED_GULLY {
            behind
        } else {
            0.0
        };
        if out > 0.0 {
            let bridge: Vec<Plane> = sides.iter().copied().chain(moved(out)).collect();
            let deep = lerp([0.9, 1.4], r(1.95));
            rocks.push(piece(
                RockPlace::Top,
                upper - deep,
                upper,
                out,
                &bridge,
                stone,
            ));
        }
        // A thin slab peeling off its front at one edge, standing on the
        // ledge or in the water, its top leaning out from the face.
        if wide > 3.5 * scale && !falling && r(2.0) < SLAB_SHARE {
            let side = if r(2.1) < 0.5 { -1.0 } else { 1.0 };
            let (foot, room) = match broken {
                Some((at_y, out)) => (at_y, out),
                None => (bottom, 1.7),
            };
            let head = foot + (upper - foot) * lerp([0.4, 0.85], r(2.2));
            let across = (lerp([1.8, 5.0], r(2.3)) * scale).min(wide * 0.6);
            let thick = lerp([0.6, 1.7], r(2.4)).min(room);
            let peel = lerp([1.0, 3.0], r(2.5));
            let at_foot = mid.place(front_at(foot) - 0.04, foot) + runs3 * (side * wide * 0.5);
            let behind = Plane::through(-dipping(facing, dip - peel), at_foot, 0.0);
            let front = Plane::through(
                dipping(turned(facing, (r(2.6) - 0.5) * 6.0), dip - peel),
                at_foot + facing3 * thick,
                0.0,
            );
            let inner = Plane::through(
                flat3(turned(-runs * side, (r(2.7) - 0.5) * 24.0)),
                at_foot - runs3 * (side * across),
                0.0,
            );
            let slant = Plane::through(
                Vec3::Y + runs3 * (side * lerp([0.2, 0.6], r(2.8))) + facing3 * 0.2,
                mid.place(front_at(head), head) + runs3 * (side * (wide * 0.5 - across * 0.5)),
                0.0,
            );
            let corner = Plane::through(
                facing3 * 0.6 + Vec3::Y * 0.6 + runs3 * (side * 0.5),
                mid.place(front_at(head) - thick, head) + runs3 * (side * wide * 0.5),
                lerp([0.2, 0.6], r(2.9)),
            );
            let planes = [
                sides[usize::from(side > 0.0)],
                behind,
                front,
                inner,
                slant,
                corner,
            ];
            let near = front_at(foot) - thick - 0.6;
            let far =
                front_at(foot) + (head - foot) * (dip - peel).max(0.0).to_radians().tan() + 0.5;
            let size = Vec3::new(across + overlap + 2.0, head - foot, far - near);
            let middle = mid.place((near + far) * 0.5, (foot + head) * 0.5)
                + runs3 * (side * (wide * 0.5 + overlap - size.x * 0.5));
            rocks.push(CoastRock {
                place: RockPlace::Slab,
                middle,
                facing,
                turn: 0.0,
                lean: 0.0,
                roll: 0.0,
                size,
                cuts: planes.iter().map(|p| p.to_rock(middle, facing)).collect(),
                soil: 0.0,
                stone,
            });
        }
        let foot_front = front_at(water) - ledge;
        // In places a slope of scree at its foot running out into gravel,
        // blocks lying on it.
        let scree = crate::coast::foot_scree(at);
        if scree > 0.3 && rise > SCREE_LEAST_RISE && !falling {
            let rs = |salt: f32| hash(k * 19.0 + salt, 7.7);
            // As high along it as its neighbours' (they meet), coming and
            // going with it.
            let tall = 0.5 + 0.5 * crate::river::wobble(at, 19.0, seed * 3.0);
            let high = lerp([5.0, 11.0], tall) * scale * smoothstep((scree - 0.3) / 0.4).max(0.4);
            let run = high * SCREE_RUN + lerp([2.0, 5.0], rs(0.2)) + 2.0;
            let back = foot_front + 0.4;
            // Wide enough to meet its neighbours' across a recess.
            let size = Vec3::new(wide + 8.0, high, run);
            let middle = mid.place(back - run * 0.5, water + high * 0.5);
            let heap = CoastRock {
                place: RockPlace::Scree,
                middle,
                facing,
                turn: 0.0,
                lean: 0.0,
                roll: 0.0,
                size,
                cuts: Vec::new(),
                soil: 0.0,
                stone,
            };
            // Its stones over it, row by row from its toe up, the biggest
            // at the toe, sunk about half in, lying with the slope; a few
            // big ones at the toe stood on (they collide).
            let slope = high * SCREE_RUN;
            let stones_from = rocks.len();
            let mut out = slope;
            let mut row = 0.0;
            while out > 0.6 && rocks.len() - stones_from < SCREE_STONES {
                row += 1.0;
                let t = out / slope;
                let size_here = lerp([0.8, 1.3], t) * (1.0 + 1.8 * t * t) * scale.max(0.6);
                // (Over its sides too, where it fades down: bare, they
                // showed as smooth ground beside the stones.)
                let mut across = -(wide * 0.5 + 4.0);
                let mut j = 0.0;
                while across < wide * 0.5 + 4.0 && rocks.len() - stones_from < SCREE_STONES {
                    j += 1.0;
                    let rj = |salt: f32| rs(salt + row * 7.1 + j * 2.3);
                    let big = size_here * lerp([0.7, 1.3], rj(0.4));
                    across += big * lerp([0.5, 0.9], rj(0.5)) / SCREE_COVER;
                    if rj(0.45) > SCREE_COVER + 0.15 {
                        continue;
                    }
                    let here_out = out + (rj(0.6) - 0.5) * big * 0.6;
                    let (p, _) = point_at(curve, &alongs, at + across);
                    let p = p + mid.landward * (back - here_out);
                    let Some(ground) = scree_height(&heap, p) else {
                        continue;
                    };
                    let size = Vec3::new(
                        big * lerp([0.9, 1.4], rj(0.8)),
                        big * lerp([0.45, 0.75], rj(0.9)),
                        big,
                    );
                    let stood_on = t > 0.8 && big > 2.0 * scale.max(0.6);
                    rocks.push(CoastRock {
                        place: if stood_on {
                            RockPlace::Rubble
                        } else {
                            RockPlace::Talus
                        },
                        middle: Vec3::new(p.x, ground + size.y * 0.05, p.y),
                        facing,
                        turn: (rj(1.0) - 0.5) * 70.0,
                        // Lying with the slope (35 degrees, its front
                        // down it), give or take.
                        lean: 35.0 * 0.8 + (rj(1.1) - 0.5) * 24.0,
                        roll: (rj(1.2) - 0.5) * 30.0,
                        size,
                        cuts: rubble_cuts(size, &rj).into_iter().take(4).collect(),
                        stone: stone_of(warmth + (rj(1.3) - 0.5) * 0.2),
                        soil: 0.0,
                    });
                }
                out -= size_here * lerp([0.55, 0.75], rs(row * 3.3)) / SCREE_COVER.sqrt();
            }
            rocks.push(heap);
        }
        // Where a strip of beach lies at its foot, slabs fallen from the
        // face lie on it; rubble piled in front of it in places.
        let rw = |salt: f32| hash(k * 11.0 + salt, 4.4);
        let beach = crate::coast::foot_beach(at);
        if beach > 0.4 {
            let rs = |salt: f32| hash(k * 17.0 + salt, 6.2);
            for j in 0..(1 + (rs(0.1) * 2.5) as usize) {
                let rj = |salt: f32| rs(salt + j as f32 * 1.7);
                let big = (1.5 + 3.5 * rj(0.2)) * scale.max(0.5);
                let size = Vec3::new(
                    big * lerp([1.2, 2.0], rj(0.3)),
                    big * lerp([0.25, 0.45], rj(0.4)),
                    big * lerp([0.8, 1.2], rj(0.5)),
                );
                let s = foot_front - (1.5 + 3.0 * rj(0.6)) * scale - size.z * 0.3;
                let (p, _) = point_at(curve, &alongs, at + (rj(0.7) - 0.5) * wide);
                let p = p + mid.landward * s;
                let y = placement
                    .ground_y(data, p.x, p.y)
                    .unwrap_or(water)
                    .max(water - 1.0)
                    + size.y * 0.2;
                rocks.push(CoastRock {
                    place: RockPlace::Rubble,
                    middle: Vec3::new(p.x, y, p.y),
                    facing,
                    turn: (rj(0.8) - 0.5) * 70.0,
                    lean: (rj(0.9) - 0.5) * 40.0,
                    roll: (rj(1.0) - 0.5) * 30.0,
                    size,
                    cuts: rubble_cuts(size, &rj),
                    stone: stone_of(warmth + (rj(1.1) - 0.5) * 0.2),
                    soil: 0.0,
                });
            }
        }
        let rr = |salt: f32| hash(k * 13.0 + salt, 2.7);
        let piled = (at / (rise * 0.8).max(4.0) + seed * 2.1).sin() + 0.5 * (rr(0.9) - 0.5);
        let pieces = if piled > 0.35 {
            1 + (rr(0.95) * 2.5) as usize
        } else {
            usize::from(rw(0.9) > 0.85)
        };
        for j in 0..pieces {
            let rj = |salt: f32| hash(k * 13.0 + j as f32 * 3.1 + salt, 2.7);
            let big = (1.2 + 4.0 * rj(0.1) * rj(0.2)) * scale.max(0.5);
            let s = foot_front - (0.8 + 4.0 * rj(0.4)) * scale;
            let (p, _) = point_at(curve, &alongs, at + (rj(0.3) - 0.5) * wide);
            let p = p + mid.landward * s;
            let y = placement
                .ground_y(data, p.x, p.y)
                .unwrap_or(water - 3.0)
                .max(water - 3.0)
                + big * 0.3;
            let size = Vec3::new(
                big * lerp([0.9, 1.4], rj(0.5)),
                big * lerp([0.5, 0.9], rj(0.6)),
                big,
            );
            rocks.push(CoastRock {
                place: RockPlace::Rubble,
                middle: Vec3::new(p.x, y, p.y),
                facing,
                turn: rj(0.7) * 360.0,
                lean: (rj(0.6) - 0.5) * 30.0,
                roll: (rj(0.8) - 0.5) * 30.0,
                size,
                cuts: rubble_cuts(size, &rj),
                stone: if y < water + 2.0 {
                    WET_STONE
                } else {
                    stone_of(warmth + (rj(1.1) - 0.5) * 0.2)
                },
                soil: 0.0,
            });
        }
        along += wide;
    }
    lay_runs(&mut rocks);
    rocks
}

/// Sets every rock's [`CoastRock::soil`]: along each run of top blocks
/// whose tops (with their roll) are within [`TOP_RUN`] of each other,
/// [`SOIL_OVER`] over the run's highest, and the run's blocks all its
/// middle one's stone (the colour drifts slowly along a cliff; one stone
/// is one draw). A top block alone at a step of more than twice
/// [`TOP_RUN`] from both neighbours (where a cliff comes down to the
/// water at its ends) is left bare ([`BARE`]): it can stand with the
/// rest, as soil over it would lie under their box. The rest, their own
/// top.
fn lay_runs(rocks: &mut [CoastRock]) {
    let tops: Vec<usize> = (0..rocks.len())
        .filter(|&i| rocks[i].place == RockPlace::Top)
        .collect();
    let high =
        |rock: &CoastRock| rock.top() + rock.size.x * 0.5 * rock.roll.to_radians().sin().abs();
    let mut start = 0;
    while start < tops.len() {
        let first = high(&rocks[tops[start]]);
        let (mut low, mut top) = (first, first);
        let mut end = start + 1;
        while let Some(&next) = tops.get(end) {
            let h = high(&rocks[next]);
            if h.max(top) - h.min(low) > TOP_RUN {
                break;
            }
            (low, top) = (h.min(low), h.max(top));
            end += 1;
        }
        let step = |j: Option<usize>| {
            j.and_then(|j| tops.get(j))
                .is_none_or(|&n| (high(&rocks[n]) - first).abs() > 2.0 * TOP_RUN)
        };
        let level = if end == start + 1 && step(start.checked_sub(1)) && step(Some(end)) {
            BARE
        } else {
            top + SOIL_OVER
        };
        let stone = rocks[tops[(start + end) / 2]].stone;
        for &i in &tops[start..end] {
            rocks[i].soil = level;
            rocks[i].stone = stone;
        }
        start = end;
    }
    for rock in rocks.iter_mut().filter(|r| r.place != RockPlace::Top) {
        rock.soil = rock.top();
    }
}

/// How far in from a top block's front the soil laid over it stops, at
/// world (`x`, `z`): a ragged line, mostly at its front (the turf over
/// the lip), here and there a little back, the rock showing.
pub(crate) fn soil_edge(x: f32, z: f32) -> f32 {
    let t = x + 0.7 * z;
    (0.4 + 0.9 * (t * 0.41).sin() + 0.6 * (t * 1.37 + 0.7).sin()).clamp(0.0, 1.8)
}

/// Lays the soil over `rocks`' top blocks in `data`: over them
/// [`SOIL_OVER`] deep out to a ragged line short of their fronts (only
/// some rock showing), cut [`SOIL_CUT`] under their tops in front of that
/// line, and eased back up to the land behind and beside them. Only
/// lowers the ground, but over a top block (where it lies on it). The
/// samples it changed, or `None`.
pub fn lay_soil(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
    water: f32,
) -> Option<SampleRect> {
    let soil = lay_soil_over(data, placement, rocks);
    let cleared = clear_faces(data, placement, rocks, water, false);
    let holed = hole_walls(data, placement, rocks);
    [soil, cleared, holed].into_iter().flatten().reduce(|a, b| {
        SampleRect::new(
            a.x0.min(b.x0),
            a.z0.min(b.z0),
            a.x1.max(b.x1),
            a.z1.max(b.z1),
        )
    })
}

/// One station along the top edge of a cliff face drawn as one surface
/// (`procedural::cliff_face::relief`), a column apart: the soil is laid
/// from these rather than from the blocks' tops, so it follows the face's
/// own edge, rolled back into the ground, with no steps between blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilEdge {
    /// The face's top at its front (world).
    pub at: Vec3,
    /// Seaward, across the cliff (world X, Z; a unit long).
    pub out: Vec2,
    /// How far back from `at` the soil's ragged edge stands, in units.
    pub lip: f32,
    /// At an end of a run of the face (its first or last column): along
    /// the edge, away from the run (a unit long); zero elsewhere.
    pub beyond: Vec2,
}

/// How far under the face's top the ground is cut in front of the
/// soil's edge (under the rock rolling over there).
const EDGE_CUT: f32 = 1.5;
/// How far back from its edge the soil eases from one level over the top
/// to the land behind, with [`SOIL_EASE`].
const EDGE_FLAT: f32 = 5.0;

/// How far along the edge from its nearest station a point may be and
/// still lie in front of it (stations are a column apart: further is
/// where the edge turns a corner, behind another part of it).
const STATION_BESIDE: f32 = 1.0;
/// How far further back than soil built up behind a cliff's top its paint
/// is read from (the land's, not the cliff's rock it covers).
const LAND_PAINT_BACK: f32 = 20.0;
/// How far behind a face's top edge the soil reaches at most: over land
/// lower than the top, it slopes down at [`SOIL_SLOPE`] for up to this.
const FILL_REACH: f32 = 50.0;
/// How far back from its front a cliff face's top runs under the soil, and
/// how far down it has dropped by then (units; `procedural::cliff_face::
/// relief`'s top strip, its rows past the face's): steeply enough that
/// land falling away behind a cliff still covers it. The soil keeps over
/// it.
pub const EDGE_STRIP: [(f32, f32); 4] = [(1.0, 0.1), (3.5, 0.5), (8.0, 1.8), (14.0, 4.0)];

/// How far the top strip has dropped `back` units behind the face's
/// front ([`EDGE_STRIP`], straight between its rows), or `None` past it.
fn strip_drop(back: f32) -> Option<f32> {
    let mut last = (0.0, 0.0);
    for &(at, drop) in &EDGE_STRIP {
        if back <= at {
            let t = ((back - last.0) / (at - last.0)).max(0.0);
            return Some(last.1 + (drop - last.1) * t);
        }
        last = (at, drop);
    }
    None
}

/// The station of `edge` nearest world `at` (X, Z): its index, how far
/// seaward of it `at` is, how far past the edge's end (0 within it), and
/// how far along the edge from it.
fn nearest_station(edge: &[SoilEdge], at: Vec2) -> Option<(usize, f32, f32, f32)> {
    let (k, station) = edge.iter().enumerate().min_by(|a, b| {
        let da = Vec2::new(a.1.at.x, a.1.at.z).distance_squared(at);
        let db = Vec2::new(b.1.at.x, b.1.at.z).distance_squared(at);
        da.total_cmp(&db)
    })?;
    let rel = at - Vec2::new(station.at.x, station.at.z);
    let across = rel.dot(station.out);
    let beside = rel.dot(station.out.perp()).abs();
    let past = past_end(station, rel);
    Some((k, across, past, beside))
}

/// How far behind the soil's edge the ground is kept up to the turf's
/// level, in units: the turf over the edge lies just over it this far,
/// then runs down under the ground (`soil_along`). Behind that it eases
/// down at [`SOIL_SLOPE`].
const TURF_FLOOR: f32 = 4.0;
/// How far behind the soil's edge the cliff's turf lies level over the
/// ground, in units (`procedural::cliff_face::relief`), before it runs
/// down under it: the soil there is kept no higher than the turf, then
/// may rise at [`TURF_CAP_SLOPE`] to higher land.
pub const TURF_OVER: f32 = 3.2;
const TURF_CAP_SLOPE: f32 = 0.5;
/// How far beside a station its turf counts toward that level, in units,
/// and how quickly it counts for less (the spread of its weight): the turf
/// runs straight back from each station, so a sample takes the level of
/// the ones it lies between.
const TURF_BESIDE: f32 = 2.0;
const TURF_SPREAD: f32 = 0.7;
/// How far beside a column of the face's top strip the soil is kept over
/// that column's own height, in units: half the columns' spacing, so
/// straight behind one (`soil_along`).
const STRIP_NEAR: f32 = 0.35;

/// How far behind another station's soil edge a sample beside the
/// nearest is laid as soil behind that one, in units (`soil_along`).
const TURN_REACH: f32 = 8.0;

/// How far behind the soil's edge [`clear_rim_paint`] takes the cliff's
/// paint off the ground, in units.
const RIM_PAINT_BACK: f32 = 3.0;

/// Takes the cliff's paint `layer` off the ground along its face's top
/// `edge`: from a unit in front of the face's top to [`RIM_PAINT_BACK`]
/// behind the soil's edge. The ground's first unit or so there drops
/// steeply to the face (or into a notch where the edge steps back), so a
/// rock layer that shows on steep ground showed there, a pale grey shelf
/// with no grass between the turf and the grass behind it (2026-12-30).
/// Ground lower than the cut under the soil's edge keeps it. Its shape is
/// left as it is. The rect it changed, if any.
pub fn clear_rim_paint(
    data: &mut TerrainData,
    placement: &Placement,
    edge: &[SoilEdge],
    layer: usize,
) -> Option<SampleRect> {
    if layer >= axcenity_core::MAX_TERRAIN_LAYERS {
        return None;
    }
    let (size_x, size_z) = data.size();
    let reach = RIM_PAINT_BACK + 2.0;
    let (x0, z0, x1, z1) = rect_round(data, placement, edge, reach, (size_x - 1, size_z - 1))?;
    let mut clear = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let i = z * size_x + x;
            if data.paint()[i][layer] == 0 {
                continue;
            }
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let Some((k, across, past, _)) = nearest_station(edge, world) else {
                continue;
            };
            // Not on ground lower than the cut under the soil's edge: a
            // wall or slot the turf can't cover keeps its rock (its grass
            // and soil photographs stretched down it in streaks).
            let deep = placement.world_y(data.heights()[i]) < edge[k].at.y - EDGE_CUT - 0.5;
            if past <= 0.0 && !deep && (-(edge[k].lip + RIM_PAINT_BACK)..=1.0).contains(&across) {
                clear.push(i);
            }
        }
    }
    if clear.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let paint = data.paint_mut_in(rect);
    for i in clear {
        paint[i][layer] = 0;
    }
    Some(rect)
}

/// Lays the soil along a cliff face's top `edge` in `data`: level,
/// [`SOIL_OVER`] over the face's top, out to the edge's ragged line, cut
/// under the top in front of it (the rock rolls over there, and turf
/// hangs over it, the caller's), and eased to the land behind and past
/// its ends; then shapes the ground to `rocks`' scree slopes ([`clear_faces`];
/// the surface hides the ground in front of the blocks) and cuts out the
/// cells that would hang as a wall over the edge. The samples it changed,
/// or `None`.
pub fn lay_soil_along(
    data: &mut TerrainData,
    placement: &Placement,
    edge: &[SoilEdge],
    rocks: &[CoastRock],
    water: f32,
) -> Option<SampleRect> {
    let soil = soil_along(data, placement, edge);
    // Only the scree slopes: the surface stands at the blocks' fronts or
    // in front of them (it closes the recesses they leave), so the ground
    // in front of a block is behind it, and clearing it dug pits in the
    // soil behind the top and, at a cliff's end, inside the surface's own
    // collision, where a walker fell through the world (2026-12-30).
    let cleared = clear_faces(data, placement, rocks, water, true);
    let holed = holes_along(data, placement, edge);
    [soil, cleared, holed].into_iter().flatten().reduce(|a, b| {
        SampleRect::new(
            a.x0.min(b.x0),
            a.z0.min(b.z0),
            a.x1.max(b.x1),
            a.z1.max(b.z1),
        )
    })
}

/// The sample rect round `edge`, `reach` units out, clamped to `data`.
fn rect_round(
    data: &TerrainData,
    placement: &Placement,
    edge: &[SoilEdge],
    reach: f32,
    last: (usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for s in edge {
        low = low.min(placement.to_grid(data, s.at.x - reach, s.at.z - reach));
        high = high.max(placement.to_grid(data, s.at.x + reach, s.at.z + reach));
    }
    let x0 = (low.x.floor().max(0.0) as usize).min(last.0);
    let z0 = (low.y.floor().max(0.0) as usize).min(last.1);
    let x1 = (high.x.ceil().max(0.0) as usize).min(last.0);
    let z1 = (high.y.ceil().max(0.0) as usize).min(last.1);
    (x1 > x0 && z1 > z0).then_some((x0, z0, x1, z1))
}

/// How far past the end of its run of the face `rel` (from `station`)
/// lies, beyond half a column: 0 for a station within a run, or beside
/// the run rather than beyond it.
fn past_end(station: &SoilEdge, rel: Vec2) -> f32 {
    (rel.dot(station.beyond) - 0.6).max(0.0)
}

/// The soil's height `away` units behind `station`'s soil edge over
/// ground at `here`: from the edge's level, easing up to land standing
/// higher over [`SOIL_EASE`], as over the blocks' tops; over land lower
/// (the shaped ground dips behind a cliff's top, under where the blocks
/// stood) level for [`EDGE_FLAT`] and [`SOIL_EASE`], then sloping down to
/// it at [`SOIL_SLOPE`] (2026-12-30: easing straight down to it left a dip
/// a walker couldn't climb out of).
fn soil_height(station: &SoilEdge, here: f32, away: f32) -> f32 {
    let level = station.at.y + SOIL_OVER;
    if here >= level {
        level + (here - level) * smoothstep((away / SOIL_EASE).min(1.0))
    } else {
        (level - (away - EDGE_FLAT - SOIL_EASE).max(0.0) * SOIL_SLOPE).max(here)
    }
}

/// How far beside a station, past [`STATION_BESIDE`], a sample starts to
/// count as further from its edge than it lies behind it, in units.
const STRIP_SIDE: f32 = 3.0;

/// How far behind a face's top the ground is read as it rises to land
/// standing higher further back, in units ([`land_behind`]).
const BANK_REACH: f32 = 30.0;

/// The ground over `rect` (x0, z0, x1, z1, samples, inclusive) as the
/// soil reads it, world heights, a row of the rect at a time: as it is,
/// but where a sample within [`BANK_REACH`] behind the top (`behind`) lies
/// lower than land further back, raised to slope down from that land at
/// [`SOIL_SLOPE`]: the soil laid level from the top, sloping down behind,
/// met higher land behind a dip in a bare bank up to 4 units high
/// (2026-12-30, the whole cliff's top: a grey strip along the land).
fn land_behind(
    data: &TerrainData,
    placement: &Placement,
    rect: (usize, usize, usize, usize),
    behind: &[bool],
) -> Vec<f32> {
    let (size_x, _) = data.size();
    let (x0, z0, x1, z1) = rect;
    let (w, h) = (x1 - x0 + 1, z1 - z0 + 1);
    let heights = data.heights();
    let mut land: Vec<f32> = (0..w * h)
        .map(|i| placement.world_y(heights[(z0 + i / w) * size_x + x0 + i % w]))
        .collect();
    let step = placement.size.x / (size_x - 1) as f32 * SOIL_SLOPE;
    let diagonal = step * std::f32::consts::SQRT_2;
    let pull = |land: &mut Vec<f32>, x: usize, z: usize, dx: isize, dz: isize| {
        let (nx, nz) = (x as isize + dx, z as isize + dz);
        if nx < 0 || nz < 0 || nx >= w as isize || nz >= h as isize {
            return;
        }
        let from =
            land[nz as usize * w + nx as usize] - if dx != 0 && dz != 0 { diagonal } else { step };
        let i = z * w + x;
        if from > land[i] {
            land[i] = from;
        }
    };
    for _ in 0..2 {
        for z in 0..h {
            for x in 0..w {
                if behind[z * w + x] {
                    for (dx, dz) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] {
                        pull(&mut land, x, z, dx, dz);
                    }
                }
            }
        }
        for z in (0..h).rev() {
            for x in (0..w).rev() {
                if behind[z * w + x] {
                    for (dx, dz) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                        pull(&mut land, x, z, dx, dz);
                    }
                }
            }
        }
    }
    land
}

fn soil_along(
    data: &mut TerrainData,
    placement: &Placement,
    edge: &[SoilEdge],
) -> Option<SampleRect> {
    let (size_x, size_z) = data.size();
    let reach = FILL_REACH;
    let (x0, z0, x1, z1) = rect_round(data, placement, edge, reach, (size_x - 1, size_z - 1))?;
    let w = x1 - x0 + 1;
    let nearest: Vec<Option<(usize, f32, f32, f32)>> = (z0..=z1)
        .flat_map(|z| (x0..=x1).map(move |x| (x, z)))
        .map(|(x, z)| {
            nearest_station(
                edge,
                placement.to_world_xz(data, Vec2::new(x as f32, z as f32)),
            )
        })
        .collect();
    let behind: Vec<bool> = nearest
        .iter()
        .map(|n| {
            n.is_some_and(|(k, across, past, _)| {
                let back = -across - edge[k].lip;
                past <= 0.0 && (0.0..BANK_REACH).contains(&back)
            })
        })
        .collect();
    let land = land_behind(data, placement, (x0, z0, x1, z1), &behind);
    let heights = data.heights();
    let paint = data.paint();
    let grass = data.grass();
    let mut changes = Vec::new();
    let mut repaint = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let here = placement.world_y(heights[z * size_x + x]);
            let ground = land[(z - z0) * w + x - x0];
            let Some((k, across, past, beside)) = nearest[(z - z0) * w + x - x0] else {
                continue;
            };
            let station = &edge[k];
            let back = -across - station.lip;
            // Beside the nearest station, where the edge turns a corner, but
            // straight behind another's soil edge: soil, as behind that
            // one. Left as it was, the ground there stayed down at the
            // face's foot, a slot seen into from the top with streaked
            // walls (2026-12-30, a notch where the edge steps back).
            let behind_another = back < 0.0
                && past <= 0.0
                && beside > STATION_BESIDE
                && edge.iter().any(|s| {
                    let rel = world - Vec2::new(s.at.x, s.at.z);
                    let behind = -rel.dot(s.out) - s.lip;
                    (0.0..TURN_REACH).contains(&behind)
                        && rel.dot(s.out.perp()).abs() <= STATION_BESIDE
                        && past_end(s, rel) <= 0.0
                });
            let new = if back < 0.0 && !behind_another {
                // In front of the soil's edge: under the rock, near it
                // (and only right in front of a station).
                if past > 0.0 || across > 3.0 || beside > STATION_BESIDE {
                    continue;
                }
                here.min(station.at.y - EDGE_CUT)
            } else {
                // Behind it: see `soil_height`.
                if back.max(past) >= FILL_REACH {
                    continue;
                }
                // What each station near it would make of it, evened by
                // how near each is: the nearest alone changing from one to
                // the next left a wall in the ground where the top drops
                // quickly (toward a cliff's end) or where one run of the
                // surface ends and the next starts a step higher
                // (2026-12-30).
                let spread = 1.0 + 0.5 * back.max(past);
                let nearest = Vec2::new(station.at.x, station.at.z).distance(world);
                let (mut sum, mut weights) = (0.0, 0.0);
                // And over the face's top running back under the ground
                // right behind a station, none past a run's end: kept
                // apart from the evening, which brought it under the top
                // where stations beside it had none to keep.
                let mut strip = f32::MIN;
                let (mut strip_sum, mut strip_weights) = (0.0, 0.0);
                // Right behind the edge, at the turf laid over it (the
                // caller's), as level as the turf the sample lies under:
                // evened, the soil dipped under it where one run of the
                // face's top meets the next a step lower, and the turf
                // stood over the ground like a board, or rose over a lower
                // run's turf next to a higher one, a bank with a dark slot
                // at its foot (2026-12-30). Easing down behind it, or up to
                // higher land, at slopes the rock paint doesn't show on.
                let (mut turf_sum, mut cap_sum, mut turf_weights) = (0.0, 0.0, 0.0);
                for s in edge {
                    let rel = world - Vec2::new(s.at.x, s.at.z);
                    let d = (rel.length() - nearest) / spread;
                    if d > 3.0 {
                        continue;
                    }
                    let across = rel.dot(s.out);
                    let back = -across - s.lip;
                    if back < 0.0 {
                        continue;
                    }
                    let past = past_end(s, rel);
                    // How far from this station's edge, counting how far
                    // beside it too: by its facing alone, a station far
                    // down the line counted a sample beside its own stretch
                    // as right behind it, and eased the land there down to
                    // its top (2026-12-30: a later cliff's end dug a trench
                    // in the top of an earlier one beside it).
                    let side = rel.dot(s.out.perp()).abs();
                    let away = back.max(past).max(side - STRIP_SIDE);
                    // Over the strip as it runs between the columns near
                    // it, weighted as the turf is, and over it straight
                    // behind a column: the highest within a station's
                    // reach beside it raised the ground over a lower run's
                    // turf beside a higher one (2026-12-30).
                    if past <= 0.0
                        && side < TURF_BESIDE
                        && let Some(drop) = strip_drop(-across)
                    {
                        let w = (-(side / TURF_SPREAD).powi(2)).exp();
                        strip_sum += w * (s.at.y - drop + 0.3);
                        strip_weights += w;
                        if side <= STRIP_NEAR {
                            strip = strip.max(s.at.y - drop + 0.3);
                        }
                    }
                    if past <= 0.0 && side < TURF_BESIDE {
                        let w = (-(side / TURF_SPREAD).powi(2)).exp();
                        turf_sum += w
                            * (s.at.y + SOIL_OVER
                                - 0.1
                                - (back - TURF_FLOOR).max(0.0) * SOIL_SLOPE);
                        cap_sum +=
                            w * (s.at.y + SOIL_OVER + (back - TURF_OVER).max(0.0) * TURF_CAP_SLOPE);
                        turf_weights += w;
                    }
                    let w = (-d * d).exp();
                    sum += soil_height(s, ground, away) * w;
                    weights += w;
                }
                if weights <= 0.0 {
                    continue;
                }
                let (turf, cap) = if turf_weights > 0.0 {
                    (turf_sum / turf_weights, cap_sum / turf_weights)
                } else {
                    (f32::MIN, f32::MAX)
                };
                if strip_weights > 0.0 {
                    strip = strip.max(strip_sum / strip_weights);
                }
                (sum / weights).min(cap).max(strip).max(turf)
            };
            if (new - here).abs() > 1e-4 {
                changes.push((z * size_x + x, placement.height_of(new).clamp(0.0, 1.0)));
            }
            // Soil behind the top, and soil built up over the shaped ground
            // further back (painted as the cliff's rock, it grew no grass):
            // the land's paint and painted grass, from well behind it.
            if across < -edge[k].lip && (new > here + 0.2 || -across < EDGE_FLAT + SOIL_EASE + 4.0)
            {
                let out = edge[k].out;
                let land = placement.to_grid(
                    data,
                    world.x - out.x * LAND_PAINT_BACK,
                    world.y - out.y * LAND_PAINT_BACK,
                );
                let (lx, lz) = (land.x.round(), land.y.round());
                if lx >= 0.0 && lz >= 0.0 && (lx as usize) < size_x && (lz as usize) < size_z {
                    let from = lz as usize * size_x + lx as usize;
                    repaint.push((z * size_x + x, paint[from], grass.get(from).copied()));
                }
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let heights = data.heights_mut_in(rect);
    for (i, height) in changes {
        heights[i] = height;
    }
    if !repaint.is_empty() {
        let paint = data.paint_mut_in(rect);
        for &(i, weights, _) in &repaint {
            paint[i] = weights;
        }
        // And its painted grass, if the terrain has any.
        if data.has_grass() {
            let grass = data.grass_mut_in(rect);
            for (i, _, weights) in repaint {
                if let Some(weights) = weights {
                    grass[i] = weights;
                }
            }
        }
    }
    Some(rect)
}

/// Cuts out the cells over a face's top `edge` whose corners differ by
/// over [`HOLE_SPAN`], their highest on the top or just in front of it:
/// the ground from the soil down to the cleared foot in front, which
/// would hang as a smooth wall over the rock.
fn holes_along(
    data: &mut TerrainData,
    placement: &Placement,
    edge: &[SoilEdge],
) -> Option<SampleRect> {
    let (size_x, size_z) = data.size();
    let (x0, z0, x1, z1) = rect_round(data, placement, edge, 4.0, (size_x - 2, size_z - 2))?;
    let mut cut = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            if data.is_hole(x, z) {
                continue;
            }
            let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
                .map(|(cx, cz)| placement.sample_point(data, cx, cz));
            let lowest = corners.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let top = corners
                .iter()
                .copied()
                .fold(corners[0], |a, b| if b.y > a.y { b } else { a });
            if top.y - lowest < HOLE_SPAN {
                continue;
            }
            let Some((k, across, past, beside)) = nearest_station(edge, Vec2::new(top.x, top.z))
            else {
                continue;
            };
            let station = &edge[k];
            if past == 0.0
                && beside <= STATION_BESIDE
                && across <= 0.8
                && across >= -(station.lip + 1.5)
                && top.y <= station.at.y + SOIL_OVER + 0.4
            {
                cut.push((x, z));
            }
        }
    }
    if cut.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let holes = data.holes_mut_in(rect);
    for (x, z) in &cut {
        holes[z * size_x + x] = true;
    }
    Some(rect)
}

/// How much a cell's corners may differ in height, over a rock, before it's
/// cut out of the terrain ([`hole_walls`]).
const HOLE_SPAN: f32 = 3.0;

/// Cuts out of the terrain each cell that would hang as a wall beside a
/// rock: one whose corners differ by over [`HOLE_SPAN`] with its highest on
/// the rock (the soil over a top beside the drop at its front or its side,
/// where a fin stands out past its neighbour). A heightfield can't follow
/// a rock's side between two samples, so its triangles ran from the soil
/// down to the cleared ground just outside it, a smooth wall of soil
/// draped over the rock (the first engine pictures, 2026-12-29); the rock
/// is the surface there. Holes are only added, never filled. The rect it
/// changed, if any.
fn hole_walls(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
) -> Option<SampleRect> {
    let solid: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| {
            matches!(
                r.place,
                RockPlace::Top | RockPlace::Lower | RockPlace::Foot | RockPlace::Slab
            )
        })
        .collect();
    if solid.is_empty() {
        return None;
    }
    let (size_x, size_z) = data.size();
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for rock in &solid {
        let reach = rock.size.x.max(rock.size.z);
        low = low.min(placement.to_grid(data, rock.middle.x - reach, rock.middle.z - reach));
        high = high.max(placement.to_grid(data, rock.middle.x + reach, rock.middle.z + reach));
    }
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x - 2);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z - 2);
    let (x0, z0) = (clamp_x(low.x.floor()), clamp_z(low.y.floor()));
    let (x1, z1) = (clamp_x(high.x.ceil()), clamp_z(high.y.ceil()));
    let mut cut = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            if data.is_hole(x, z) {
                continue;
            }
            let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
                .map(|(cx, cz)| placement.sample_point(data, cx, cz));
            let lowest = corners.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let top = corners
                .iter()
                .copied()
                .fold(corners[0], |a, b| if b.y > a.y { b } else { a });
            if top.y - lowest < HOLE_SPAN {
                continue;
            }
            // Its highest corner on the rock: rock just under it.
            // (Only just under it: deeper, it cut into the soil sloped
            // over a lower fin's top, leaving it standing hollow.)
            let on_rock = [0.6, 1.2, 2.0]
                .iter()
                .any(|&d| solid.iter().any(|rock| rock.holds(top - Vec3::Y * d)));
            if on_rock {
                cut.push((x, z));
            }
        }
    }
    if cut.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let holes = data.holes_mut_in(rect);
    for (x, z) in &cut {
        holes[z * size_x + x] = true;
    }
    Some(rect)
}

/// How far landward of a sample the face is looked for when clearing the
/// ground from in front of it: past the deepest recess.
const CLEAR_REACH: f32 = 13.0;
/// How far over the water ground left in front of the face is cleared
/// down to (a recess's floor of shingle); ground already as low is left.
const CLEAR_OVER: f32 = 0.8;

/// Clears the ground left standing in front of `rocks`' face (in front of
/// a recess set back into it, or where a front leans back over it): down
/// into the rock it stands in front of, or to [`CLEAR_OVER`] over the
/// `water`, so none of it shows; or, on a scree slope ([`RockPlace::Scree`]),
/// to the slope. Only lowers it, but onto a scree slope. With `only_scree`,
/// only shapes the scree slopes.
fn clear_faces(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
    water: f32,
    only_scree: bool,
) -> Option<SampleRect> {
    let faces: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| matches!(r.place, RockPlace::Top | RockPlace::Lower | RockPlace::Foot))
        .collect();
    if faces.is_empty() {
        return None;
    }
    let (size_x, size_z) = data.size();
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for rock in &faces {
        let reach = rock.size.x.max(rock.size.z) + CLEAR_REACH;
        low = low.min(placement.to_grid(data, rock.middle.x - reach, rock.middle.z - reach));
        high = high.max(placement.to_grid(data, rock.middle.x + reach, rock.middle.z + reach));
    }
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x - 1);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z - 1);
    let (x0, z0) = (clamp_x(low.x.floor()), clamp_z(low.y.floor()));
    let (x1, z1) = (clamp_x(high.x.ceil()), clamp_z(high.y.ceil()));
    if x1 <= x0 || z1 <= z0 {
        return None;
    }
    let floor = water + CLEAR_OVER;
    let screes: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Scree)
        .collect();
    let heights = data.heights();
    let mut changes = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let here = placement.world_y(heights[z * size_x + x]);
            // On a scree slope: shaped to it (up or down), unless a rock
            // stands there.
            let scree = screes
                .iter()
                .filter_map(|rock| scree_height(rock, world))
                .reduce(f32::max);
            if let Some(scree) = scree {
                let p = Vec3::new(world.x, scree.max(here) - 0.3, world.y);
                if (scree - here).abs() > 1e-3 && !faces.iter().any(|rock| rock.holds(p)) {
                    changes.push((z * size_x + x, placement.height_of(scree).clamp(0.0, 1.0)));
                    continue;
                }
            }
            if here <= floor + 0.2 {
                continue;
            }
            if only_scree {
                continue;
            }
            let near: Vec<&CoastRock> = faces
                .iter()
                .copied()
                .filter(|rock| {
                    let reach = rock.size.length() * 0.5 + CLEAR_REACH;
                    Vec2::new(rock.middle.x, rock.middle.z).distance(world) < reach
                })
                .collect();
            let p = Vec3::new(world.x, here, world.y);
            // In a rock, or lying on one (soil over a top, or ground a
            // little over a lower one), it is hidden or walked on.
            // (Lying on one: on a ledge or a top, running on out under it,
            // not on a face leaning back: ground left on one stood as a
            // slot in front of it, 2026-12-29.)
            // (Run on out in any rock: at a joint the next fin holds it, and
            // a sample on a joint was dug into a pit, 2026-12-29.)
            let held = |at: Vec3| near.iter().any(|rock| rock.holds(at));
            if held(p)
                || near.iter().any(|rock| {
                    let out = Vec3::new(rock.facing.x, 0.0, rock.facing.y) * 0.8;
                    (1..=6).any(|d| {
                        let under = p - Vec3::Y * d as f32;
                        rock.holds(under) && held(under + out)
                    })
                })
            {
                continue;
            }
            // In front of a face: a rock straight back from it, at its
            // height or a little under (a top lies under its soil).
            let in_front = near.iter().any(|rock| {
                let back = -Vec3::new(rock.facing.x, 0.0, rock.facing.y);
                (1..=(CLEAR_REACH * 2.0) as usize).any(|i| {
                    [0.0, 1.0, 2.5]
                        .iter()
                        .any(|&d| rock.holds(p - Vec3::Y * d + back * (i as f32 * 0.5)))
                })
            });
            if !in_front {
                continue;
            }
            // Down into the rock under it, if any, or to the floor.
            let mut y = here - 0.25;
            let mut new = floor;
            while y > floor {
                let q = Vec3::new(world.x, y, world.y);
                if near.iter().any(|rock| rock.holds(q)) {
                    new = y - 0.3;
                    break;
                }
                y -= 0.25;
            }
            let new = new.max(floor).min(here);
            if here - new > 1e-3 {
                changes.push((z * size_x + x, placement.height_of(new).clamp(0.0, 1.0)));
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let heights = data.heights_mut_in(rect);
    for (i, height) in changes {
        heights[i] = height;
    }
    Some(rect)
}

/// The soil over the top blocks ([`lay_soil`]).
fn lay_soil_over(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
) -> Option<SampleRect> {
    let tops: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top && r.soil != BARE)
        .collect();
    if tops.is_empty() {
        return None;
    }
    let solid: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| matches!(r.place, RockPlace::Top | RockPlace::Lower | RockPlace::Foot))
        .collect();
    let (size_x, size_z) = data.size();
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for rock in &tops {
        let reach = rock.size.x.max(rock.size.z) + SOIL_EASE;
        let at = Vec2::new(rock.middle.x, rock.middle.z);
        low = low.min(placement.to_grid(data, at.x - reach, at.y - reach));
        high = high.max(placement.to_grid(data, at.x + reach, at.y + reach));
    }
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x - 1);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z - 1);
    let (x0, z0) = (clamp_x(low.x.floor()), clamp_z(low.y.floor()));
    let (x1, z1) = (clamp_x(high.x.ceil()), clamp_z(high.y.ceil()));
    if x1 <= x0 || z1 <= z0 {
        return None;
    }
    let heights = data.heights();
    let width = x1 - x0 + 1;
    // Each sample's new height, and whether it is soil over a top.
    let mut laid: Vec<Option<(f32, bool)>> = vec![None; width * (z1 - z0 + 1)];
    for z in z0..=z1 {
        for x in x0..=x1 {
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let here = placement.world_y(heights[z * size_x + x]);
            let (mut over, mut cut, mut ease, mut fill) =
                (None::<f32>, None::<f32>, None::<f32>, None::<f32>);
            for rock in &tops {
                let d = world - Vec2::new(rock.middle.x, rock.middle.z);
                let across = rock.facing.perp().dot(d).abs();
                let (half_w, half_d) = (rock.size.x * 0.5, rock.size.z * 0.5);
                // From its box's front (toward the water) back.
                let from_box = half_d - rock.facing.dot(d);
                let rolled = half_w * rock.roll.to_radians().sin().abs();
                let soil = rock.soil.max(rock.top() + rolled + SOIL_OVER);
                let outside = (across - half_w).max(from_box - 2.0 * half_d);
                if from_box < 0.0 {
                    continue;
                }
                let under = |at: Vec2| rock.holds(Vec3::new(at.x, rock.top() - 0.3, at.y));
                // Beside it (its box reaches past its joints, into its
                // neighbours'): how far across to it, if near.
                let outside = if outside <= 0.0 && !under(world) {
                    // The nearest of it any way round (between a cut-off
                    // corner and a joint, the old ground showed through as
                    // a pit a walker fell into).
                    let ways = (0..8).map(|w| {
                        let a = w as f32 * std::f32::consts::FRAC_PI_4;
                        Vec2::new(a.cos(), a.sin())
                    });
                    let nearest = (1..=(SOIL_EASE * 2.0) as usize)
                        .map(|i| i as f32 * 0.5)
                        .find(|&k| ways.clone().any(|way| under(world + way * k)));
                    match nearest {
                        Some(k) => k,
                        None => continue,
                    }
                } else {
                    outside
                };
                if outside <= 0.0 {
                    // On it: how far its front is, straight out
                    // from here, where the edge is read (read here, it came
                    // and went down the block, leaving a sample of soil
                    // standing alone in front of the rock: a step that
                    // held a character up).
                    let to_front = (1..=(from_box * 4.0) as usize + 1)
                        .map(|i| i as f32 * 0.25)
                        .find(|&out| !under(world + rock.facing * out))
                        .unwrap_or(from_box);
                    let front = world + rock.facing * to_front;
                    // Out through a joint into a neighbour's top, not its
                    // front: soil (taken for its edge, the old ground
                    // under it showed through as a pit).
                    let past = front + rock.facing * 0.3;
                    let inner = solid.iter().any(|other| {
                        [0.3, 1.0, 2.0, 3.0, 4.0]
                            .iter()
                            .any(|&down| other.holds(Vec3::new(past.x, rock.top() - down, past.y)))
                    });
                    if inner || to_front >= soil_edge(front.x, front.y) {
                        over = Some(over.map_or(soil, |o| o.max(soil)));
                    } else {
                        let below = rock.top() - SOIL_CUT;
                        cut = Some(cut.map_or(below, |c| c.min(below)));
                    }
                } else if outside < SOIL_EASE {
                    // Eased up to the land, but not dug into land standing
                    // well over it: under a cliff's end coming down, that
                    // dug a pit with walls between its rocks and the land
                    // behind (2026-12-29); left there, the land rises
                    // straight from the rock.
                    let up = soil + SOIL_SLOPE * outside;
                    let keep = smoothstep((here - soil - 2.0) / 4.0);
                    let up = up + (here - up).max(0.0) * keep;
                    ease = Some(ease.map_or(up, |e| e.min(up)));
                    // Over a lower neighbour's top, sloping down to it: a
                    // step of two units between them stopped a character.
                    let down = soil - SOIL_SLOPE * outside;
                    fill = Some(fill.map_or(down, |f| f.max(down)));
                }
            }
            laid[(z - z0) * width + x - x0] = match (over, cut, ease) {
                (Some(over), ..) => Some((fill.map_or(over, |f| over.max(f)), true)),
                (None, Some(cut), _) => Some((here.min(cut), false)),
                // Eased down to it, or up to it where it stands over the
                // land (a top a unit and a half over the land beside it
                // stopped a walker; ground left in front of a face by it
                // is cleared after, `clear_faces`).
                (None, None, Some(ease)) => {
                    // Raised only with rock under it or just in front:
                    // raised in front of a recessed fin, the ground stood
                    // as a smooth wall before its face (2026-12-29).
                    let backed = |y: f32| {
                        tops.iter().any(|rock| {
                            [0.0, 1.0, 2.0].iter().any(|&out| {
                                let at = world + rock.facing * out;
                                solid
                                    .iter()
                                    .any(|o| o.holds(Vec3::new(at.x, y - 1.0, at.y)))
                            })
                        })
                    };
                    let raise = fill.filter(|&f| f > here && backed(f)).unwrap_or(f32::MIN);
                    Some((here.min(ease).max(raise), false))
                }
                _ => None,
            };
        }
    }
    // Soil over neighbouring tops of different heights sloped from one to
    // the other: where a lower top lay behind a higher one, or their
    // joint ran askew, a step of two units stopped a character.
    let spacing = placement
        .to_world_xz(data, Vec2::new(1.0, 0.0))
        .distance(placement.to_world_xz(data, Vec2::ZERO));
    slope_soil(&mut laid, width, SOIL_SLOPE * spacing);
    let mut changes = Vec::new();
    for (i, cell) in laid.iter().enumerate() {
        let Some((new, _)) = *cell else { continue };
        let at = (z0 + i / width) * size_x + x0 + i % width;
        if (new - placement.world_y(heights[at])).abs() > 1e-4 {
            changes.push((at, placement.height_of(new).clamp(0.0, 1.0)));
        }
    }
    if changes.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let heights = data.heights_mut_in(rect);
    for (i, height) in changes {
        heights[i] = height;
    }
    Some(rect)
}

/// Paints layer `layer` (a cliff's foot gravel, `Coast::foot_paint`, or
/// the coast's own) over the scree slopes among `rocks`
/// ([`RockPlace::Scree`]), and over the low ground at the face's foot
/// (cleared in front of it, or a ledge at the water): left as it was, the
/// grass ran down to the water there (2026-12-29). The rect it changed,
/// if any.
pub fn paint_scree(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
    layer: usize,
) -> Option<SampleRect> {
    if layer >= axcenity_core::MAX_TERRAIN_LAYERS {
        return None;
    }
    let screes: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Scree)
        .collect();
    let feet: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Foot)
        .collect();
    let (size_x, size_z) = data.size();
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for rock in screes.iter().chain(&feet) {
        let reach = rock.size.x.max(rock.size.z);
        low = low.min(placement.to_grid(data, rock.middle.x - reach, rock.middle.z - reach));
        high = high.max(placement.to_grid(data, rock.middle.x + reach, rock.middle.z + reach));
    }
    if screes.is_empty() && feet.is_empty() {
        return None;
    }
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x - 1);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z - 1);
    let (x0, z0) = (clamp_x(low.x.floor()), clamp_z(low.y.floor()));
    let (x1, z1) = (clamp_x(high.x.ceil()), clamp_z(high.y.ceil()));
    let operation = crate::brush::Operation::Paint {
        layer,
        mode: crate::brush::PaintMode::Blend,
        locked: [false; axcenity_core::MAX_TERRAIN_LAYERS],
    };
    let mut changes = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let amount = screes
                .iter()
                .filter_map(|rock| {
                    let y = scree_height(rock, world)?;
                    let water = rock.middle.y - rock.size.y * 0.5;
                    Some(if y > water - 0.5 { 0.9 } else { 0.0 })
                })
                .fold(0.0f32, f32::max);
            // Low ground beside a foot (its bottom a unit under the water).
            let ground = placement.sample_point(data, x, z).y;
            let amount = amount.max(
                feet.iter()
                    .filter(|rock| {
                        let d = world - Vec2::new(rock.middle.x, rock.middle.z);
                        let water = rock.middle.y - rock.size.y * 0.5 + 1.0;
                        rock.facing.perp().dot(d).abs() < rock.size.x * 0.5 + FOOT_PAINT_REACH
                            && rock.facing.dot(d).abs() < rock.size.z * 0.5 + FOOT_PAINT_REACH
                            && ground < water + FOOT_PAINT_HIGH
                    })
                    .map(|_| 0.9)
                    .fold(0.0f32, f32::max),
            );
            if amount < 0.02 {
                continue;
            }
            let i = z * size_x + x;
            let painted = crate::brush::paint_sample(data.paint()[i], &operation, amount);
            if painted != data.paint()[i] {
                changes.push((i, painted));
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let paint = data.paint_mut_in(rect);
    for (i, weights) in changes {
        paint[i] = weights;
    }
    Some(rect)
}

/// Raises soil over tops (marked `true`) so that no sample of it lies more
/// than `step` under a neighbour's: two sweeps of a chamfer distance pass,
/// each sample taking the most of itself and its neighbours less the step
/// (diagonals a step and a half).
fn slope_soil(laid: &mut [Option<(f32, bool)>], width: usize, step: f32) {
    let rows = laid.len() / width;
    let at = |x: usize, z: usize| z * width + x;
    let reach = |laid: &[Option<(f32, bool)>], i: usize, from: Option<usize>, by: f32| match from
        .and_then(|j| laid[j])
    {
        Some((h, true)) => laid[i].map_or(f32::MIN, |(own, _)| own.max(h - by)),
        _ => f32::MIN,
    };
    for pass in 0..2 {
        for k in 0..rows * width {
            let k = if pass == 0 { k } else { rows * width - 1 - k };
            let (x, z) = (k % width, k / width);
            let i = at(x, z);
            if !matches!(laid[i], Some((_, true))) {
                continue;
            }
            let sign = if pass == 0 { -1i64 } else { 1 };
            let near = |dx: i64, dz: i64| {
                let (nx, nz) = (x as i64 + dx * sign, z as i64 + dz * sign);
                (nx >= 0 && nz >= 0 && (nx as usize) < width && (nz as usize) < rows)
                    .then(|| at(nx as usize, nz as usize))
            };
            let best = [
                (1, 0, step),
                (0, 1, step),
                (1, 1, step * 1.5),
                (-1, 1, step * 1.5),
            ]
            .into_iter()
            .map(|(dx, dz, by)| reach(laid, i, near(dx, dz), by))
            .fold(f32::MIN, f32::max);
            if let Some((h, _)) = &mut laid[i] {
                *h = h.max(best);
            }
        }
    }
}

#[cfg(test)]
#[path = "coast_rocks_tests.rs"]
mod tests;
