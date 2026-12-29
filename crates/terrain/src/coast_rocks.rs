//! Rock blocks for a shaped cliff (`coast::Shore::Cliff`): its face built
//! from columns of two to four blocks, each its box cut by flat planes
//! (leaning fronts, slanted beds, cut corners, split slabs), stepping out
//! and back in groups with bays and buttresses, a dark wet band of low
//! blocks along the waterline and rubble piled at its foot, and the soil
//! laid over the top blocks to a ragged edge. A heightfield has one
//! height a point, so its face is only as sharp as its sample grid and
//! smooth between; blocks give it flat faces, sharp corners and clefts.
//! Their meshes are the caller's (`procedural::cliff_face`).

use glam::{Vec2, Vec3};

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
/// The share of columns that are narrow (a slab), not wide.
pub const NARROW_SHARE: f32 = 0.25;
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
    /// A low, dark block along the waterline, out in front of the face.
    Foot,
    /// A fallen piece at the foot, partly in the water.
    Rubble,
}

/// A flat cut through a rock's box, in its own space (its middle at 0,
/// its -Z toward the water): what lies past it (`normal · p > offset`) is
/// taken off. A rock is its box cut by its cuts: flat faces, sharp edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub normal: Vec3,
    pub offset: f32,
}

impl Cut {
    /// The cut with `normal` (made unit) through `point`, taking off
    /// `depth` more beyond it.
    fn through(normal: Vec3, point: Vec3, depth: f32) -> Cut {
        let normal = normal.normalize();
        Cut {
            normal,
            offset: normal.dot(point) - depth,
        }
    }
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
}

/// A number from 0 to 1 for `n` and `seed`, the same every run.
pub(crate) fn hash(n: f32, seed: f32) -> f32 {
    let h = (n * 12.9898 + seed * 78.233).sin() * 43_758.547;
    h - h.floor()
}

fn lerp(range: [f32; 2], t: f32) -> f32 {
    range[0] + (range[1] - range[0]) * t
}

/// The colours of the cliff's one stone (linear, over its texture): grey
/// to warm tan, then the wet band's dark.
pub const STONES: [[f32; 3]; 5] = [
    [0.7, 0.7, 0.72],
    [0.77, 0.74, 0.7],
    [0.84, 0.78, 0.68],
    [0.9, 0.8, 0.64],
    WET,
];
/// The wet band's colour in [`STONES`].
pub const WET_STONE: usize = STONES.len() - 1;

/// The dry stone for `warmth` (0 grey to 1 warm tan).
fn stone_of(warmth: f32) -> usize {
    ((warmth.clamp(0.0, 1.0) * (WET_STONE - 1) as f32).round() as usize).min(WET_STONE - 1)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A crack across a column between two of its blocks, in a block's own
/// frame: its slant along the face (radians, either way), a point on its
/// line and its width.
#[derive(Clone, Copy, Debug)]
struct Crack {
    slant: f32,
    through: Vec3,
    width: f32,
}

/// The flat cuts that shape a block of `size` out of its box: its front
/// leaning back, its front corners and a back corner cut, its long edges
/// chipped at their ends (no long straight edge), and its top level (a
/// top block, under its soil) or its top and foot slanting along the
/// face. `cracks` are its top's and foot's [`Crack`]s where it shares
/// one with the block above or below, so the two sit tight along it.
fn block_cuts(
    size: Vec3,
    top_block: bool,
    cracks: [Option<Crack>; 2],
    r: &impl Fn(f32) -> f32,
) -> Vec<Cut> {
    let h = size * 0.5;
    let small = h.x.min(h.z);
    let side = |t: f32| if t < 0.5 { -1.0 } else { 1.0 };
    let mut cuts = Vec::new();
    // The front leaning back as it rises.
    let lean = lerp([3.0, 11.0], r(2.1)).to_radians();
    cuts.push(Cut::through(
        Vec3::new((r(2.2) - 0.5) * 0.15, lean.sin(), -lean.cos()),
        Vec3::new(0.0, -h.y, -h.z),
        0.0,
    ));
    // Its front corners cut at a slant, by their own small amounts and
    // tapering up or down (a big slanted corner showed as a dark gap).
    for (i, x) in [-1.0f32, 1.0].into_iter().enumerate() {
        let i = i as f32;
        let angle = lerp([30.0, 60.0], r(2.3 + i)).to_radians();
        let tilt = (r(2.5 + i) - 0.5) * 0.5;
        cuts.push(Cut::through(
            Vec3::new(x * angle.cos(), tilt, -angle.sin()),
            Vec3::new(x * h.x, 0.0, -h.z),
            small * lerp([0.06, 0.2], r(2.7 + i)),
        ));
    }
    // A back corner too, so it isn't square from the side.
    let x = side(r(2.9));
    cuts.push(Cut::through(
        Vec3::new(x, 0.0, 1.0),
        Vec3::new(x * h.x, 0.0, h.z),
        small * lerp([0.1, 0.4], r(3.0)),
    ));
    // Chips off the ends of its front edges: each deepest at a corner and
    // gone a little way along the edge.
    for (i, (x, y)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let i = i as f32;
        let deep = small * lerp([0.05, 0.16], r(10.0 + i * 0.1));
        // Down (or up) the edge from its corner.
        let reach = h.y * lerp([0.2, 0.7], r(10.5 + i * 0.1));
        cuts.push(Cut::through(
            Vec3::new(x * 0.7, y * deep / reach, -0.7),
            Vec3::new(x * h.x, y * h.y, -h.z),
            deep * 0.7,
        ));
        // Along its top or foot from the corner.
        let reach = h.x * lerp([0.2, 0.6], r(11.0 + i * 0.1));
        let deep = small * lerp([0.04, 0.12], r(11.5 + i * 0.1));
        cuts.push(Cut::through(
            Vec3::new(x * deep / reach, y * 0.7, -0.7),
            Vec3::new(x * h.x, y * h.y, -h.z),
            deep * 0.7,
        ));
    }
    if top_block {
        // Level enough for the soil, with an edge broken here and there.
        cuts.push(Cut::through(
            Vec3::new(side(r(3.1)) * 0.5, 1.0, -0.6),
            Vec3::new(0.0, h.y, -h.z),
            h.y.min(small) * lerp([0.05, 0.25], r(3.2)),
        ));
    }
    // Its top (but a top block's) and foot slanting along the face: a
    // crack across the column between it and the next.
    for (i, y) in [1.0f32, -1.0].into_iter().enumerate() {
        if top_block && i == 0 {
            continue;
        }
        let normal = |slant: f32| Vec3::new(slant.sin(), slant.cos(), 0.0) * y;
        match cracks[i] {
            // Along the crack's line, half its width off it.
            Some(crack) => cuts.push(Cut::through(
                normal(crack.slant),
                crack.through,
                crack.width * 0.5,
            )),
            None => {
                let ii = i as f32;
                let slant = lerp([3.0, 10.0], r(3.3 + ii)).to_radians() * side(r(3.5 + ii));
                cuts.push(Cut::through(
                    normal(slant),
                    Vec3::new(0.0, y * h.y, 0.0),
                    h.x * slant.sin().abs() * 0.5,
                ));
            }
        }
    }
    // A large piece gone from a front corner, above or below, now and
    // then.
    if !top_block && r(3.9) < 0.15 {
        let x = side(r(4.0));
        let y = side(r(4.1));
        cuts.push(Cut::through(
            Vec3::new(x * 0.5, y * 0.8, -0.6),
            Vec3::new(x * h.x, y * h.y, -h.z),
            h.x.min(h.y).min(h.z) * lerp([0.5, 0.9], r(4.2)),
        ));
    }
    cuts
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

/// `rock` split in two along a crack slanting across it, a little apart.
fn split_across(rock: CoastRock, r: &impl Fn(f32) -> f32) -> [CoastRock; 2] {
    let slant = lerp([8.0, 28.0], r(6.1)).to_radians() * if r(6.2) < 0.5 { -1.0 } else { 1.0 };
    let normal = Vec3::new(slant.cos(), slant.sin(), (r(6.3) - 0.5) * 0.2).normalize();
    let at = (r(6.4) - 0.5) * rock.size.x * 0.5;
    split(rock, normal, at, lerp([0.05, 0.12], r(6.5)))
}

/// `rock` with a thin slab split off its front, a little apart, leaning.
fn split_slab(rock: CoastRock, r: &impl Fn(f32) -> f32) -> [CoastRock; 2] {
    let normal = Vec3::new((r(6.6) - 0.5) * 0.3, (r(6.7) - 0.3) * 0.25, 1.0).normalize();
    let thick = lerp([0.12, 0.25], r(6.8)) * rock.size.z;
    let at = -rock.size.z * 0.5 + thick;
    split(rock, normal, at, lerp([0.05, 0.12], r(6.9)))
}

/// `rock` in two pieces either side of the plane with `normal` `at` from
/// its middle, `gap` apart.
fn split(rock: CoastRock, normal: Vec3, at: f32, gap: f32) -> [CoastRock; 2] {
    let mut one = rock.clone();
    let mut other = rock;
    one.cuts.push(Cut {
        normal,
        offset: at - gap * 0.5,
    });
    other.cuts.push(Cut {
        normal: -normal,
        offset: -at - gap * 0.5,
    });
    [one, other]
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

/// The blocks to build the face of the cliff `coast` shaped as `planned`
/// into `data` (as shaped) from: columns along it, a quarter narrow, each
/// of two to four blocks from just under its top (where its land first
/// comes within a unit of its crest, up from its steepest) down to the
/// water, out in front of the face in groups (bays and buttresses), each
/// cut out of its box; a low, dark block along the waterline in front of
/// most columns, and rubble piled in places. All sized by how high the
/// cliff stands there, so a low cove's face gets as many blocks as a high
/// cliff's. None for a beach or a quay, or where the cliff stands under
/// [`LEAST_RISE`] over the water. The same every time for the same cliff.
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
    let mut along = 1.5;
    let mut k = 0.0;
    while along < length - 1.5 {
        k += 1.0;
        let r = |salt: f32| hash(k + salt, 5.3);
        let (at, runs) = point_at(curve, &alongs, along);
        let landward = runs.perp() * to_land;
        let facing = -landward;
        let ground = |s: f32| {
            let p = at + landward * s;
            placement.ground_y(data, p.x, p.y)
        };
        // Across its band, from out in the water (a cliff's face is built
        // out past its line) to its inland end.
        let profile: Vec<(f32, f32)> = (-(out * 2.0) as i32 - 4..=(inland * 2.0) as i32)
            .filter_map(|i| {
                let s = i as f32 * 0.5;
                ground(s).map(|y| (s, y))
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
            .max_by(|&a, &b| slopes[a].total_cmp(&slopes[b]));
        let Some(steepest) = steepest.filter(|&i| slopes[i] >= 1.0) else {
            along += 3.0;
            continue;
        };
        // Its top: where the land first comes within a unit of its crest
        // (the highest ground within `CREST_REACH` landward), past any
        // ledge part way up its face; a top block on a ledge laid the soil
        // over it well under the land behind, a wall no one could walk up.
        let reach = (steepest + CREST_REACH).min(profile.len() - 1);
        let crest = profile[steepest..=reach]
            .iter()
            .map(|&(_, y)| y)
            .fold(f32::MIN, f32::max);
        let last = (steepest..reach)
            .find(|&i| profile[i + 1].1 >= crest - 1.0)
            .unwrap_or(steepest);
        // (A unit under its crest, not the ground there: steadier along
        // it, so its top blocks' tops run level for longer.)
        let top = profile[last + 1].1.min(crest - 1.0);
        let rise = top - water;
        if rise < LEAST_RISE {
            along += 3.0;
            continue;
        }
        // Where the face stands at height `y`, landward of the line.
        let face_at = |y: f32| {
            profile[..=last + 1]
                .iter()
                .rev()
                .find(|&&(_, h)| h <= y)
                .map_or(0.0, |&(s, _)| s)
        };
        let place_at = |s: f32, y: f32| {
            let p = at + landward * s;
            Vec3::new(p.x, y, p.y)
        };
        // Its outline: groups of columns standing out together (larger
        // steps than column by column), with bays between them where the
        // tops come down a little, and one or two buttresses well forward.
        let slow = along / (rise * 2.2).max(6.0);
        let outline = 0.6 * (slow + seed * 3.1).sin() + 0.4 * (slow * 2.3 + seed * 7.7).sin();
        let buttress = buttresses
            .iter()
            .map(|&(at, half)| 1.0 - smoothstep(((along - at).abs() - half * 0.6) / (half * 0.4)))
            .fold(0.0f32, f32::max);
        let narrow = r(0.15) < NARROW_SHARE && buttress < 0.5;
        let wide = if narrow {
            rise * lerp([0.13, 0.2], r(0.1))
        } else {
            rise * lerp([0.28, 0.48], r(0.1))
        }
        .max(2.0);
        // The waterline's own turn and a little more either way.
        let turn = (r(0.2) - 0.5) * 12.0;
        // Each column out in front of the face by its own amount (never
        // behind it, where the smooth face would show in front of it).
        let step = (r(0.3) * 0.06 + outline.max(0.0) * 0.14 + buttress * 0.26) * rise;
        let bay = (-outline).max(0.0) * (1.0 - buttress);
        // The colour drifts from grey to warm tan along the cliff, not
        // block by block.
        let warmth = 0.5
            + 0.35 * (along / (rise * 1.3).max(5.0) + seed * 5.3).sin()
            + 0.15 * (along / (rise * 0.45).max(2.0) + seed).sin();
        // Never over the land's edge: the soil is laid over it. All nearly
        // level (the soil over them is walked on: a step of two units
        // between neighbours stopped a character), but lower in a bay.
        let upper = top - (0.4 + r(0.4) * 0.2).min(rise * 0.1) - bay * rise * 0.05;
        // Two to four blocks a column, none the column's whole height (one
        // smooth joint the cliff's height read as cast pillars).
        let bottom = water - 1.0;
        // (Three or more on a high one, so none is its whole height.)
        let count = (2 + (r(0.5) * 2.99) as usize).max(if rise > 15.0 { 3 } else { 2 });
        let weights: Vec<f32> = (0..count)
            .map(|i| lerp([0.7, 1.3], r(1.3 + i as f32)))
            .collect();
        let total: f32 = weights.iter().sum();
        // The cracks under each block (the last one's under the water):
        // slanting a little along the face, thin, the blocks either side
        // cut to them, so they sit tight along it (cut each its own way,
        // they left wedge-shaped gaps).
        let slants: Vec<(f32, f32)> = (0..count)
            .map(|j| {
                let rj = |salt: f32| hash(k * 5.0 + j as f32 + salt, 3.3);
                let sign = if rj(0.1) < 0.5 { -1.0 } else { 1.0 };
                (
                    lerp([2.0, 9.0], rj(0.2)).to_radians() * sign,
                    lerp([0.06, 0.14], rj(0.3)),
                )
            })
            .collect();
        let mut high_at = upper;
        for (i, weight) in weights.iter().enumerate() {
            let rt = |salt: f32| hash(k * 7.0 + i as f32 + salt, 9.1);
            let top_block = i == 0;
            let high = (upper - bottom) * weight / total;
            let low_at = high_at - high;
            // Its front out past the face at its foot (the face leans back
            // as it rises), deep enough to reach into the face at its top;
            // each a little in or out of the one under it, so there are
            // ledges.
            let (near, far) = (face_at(low_at.max(water)), face_at(high_at.min(top)));
            let front = near - rise * 0.03 - step - (rt(0.7) - 0.3) * rise * 0.05;
            let deep = (far - front + 3.0).max(rise * lerp([0.24, 0.32], rt(0.6)));
            let across = wide * lerp([0.88, 1.08], rt(0.9));
            // Its box from its foot's crack to its top's (or the top),
            // each reaching across it: as tall as they rise across it.
            let reach = |slant: f32| across * 0.5 * slant.tan().abs();
            let above = if top_block {
                0.0
            } else {
                reach(slants[i - 1].0)
            };
            let below = reach(slants[i].0);
            let size = Vec3::new(across, high + above + below, deep);
            let shift = (rt(0.25) - 0.5) * wide * 0.06;
            let box_middle = high_at + above - size.y * 0.5;
            let middle =
                place_at(front + deep * 0.5, box_middle) + Vec3::new(runs.x, 0.0, runs.y) * shift;
            // The cracks' lines in its frame, through the column's middle
            // (it stands `shift` along the cliff, its own X is `to_land`
            // times the way the cliff runs).
            let crack = |(slant, width): (f32, f32), y: f32| Crack {
                slant,
                through: Vec3::new(-shift * to_land, y - box_middle, 0.0),
                width,
            };
            let cracks = [
                (!top_block).then(|| crack(slants[i - 1], high_at)),
                Some(crack(slants[i], low_at)),
            ];
            // Level along its top, so the soil lies over it; under it a
            // few lean back into the cliff, the rest a little either way
            // (no more, or its cracks open).
            let lean = if top_block {
                0.0
            } else if rt(0.8) < 0.2 {
                -lerp([1.5, 4.0], rt(0.81))
            } else {
                (rt(0.82) - 0.5) * 2.0
            };
            let roll = if top_block {
                (rt(0.85) - 0.5) * 2.0
            } else {
                0.0
            };
            let cuts = block_cuts(size, top_block, cracks, &rt);
            let stone = stone_of(warmth + (rt(1.1) - 0.5) * 0.18);
            let rock = CoastRock {
                place: if top_block {
                    RockPlace::Top
                } else {
                    RockPlace::Lower
                },
                middle,
                facing,
                turn: turn + (rt(0.3) - 0.5) * 4.0,
                lean,
                roll,
                size,
                cuts,
                stone,
                soil: 0.0,
            };
            // Split along a slanted crack into two, or a thin slab off
            // its front, now and then (never the top: its soil).
            let split = rt(1.4);
            if !top_block && !narrow && split < 0.45 {
                rocks.extend(split_across(rock, &rt));
            } else if !top_block && split > 0.7 {
                rocks.extend(split_slab(rock, &rt));
            } else {
                rocks.push(rock);
            }
            high_at = low_at;
        }
        // The wet band along the waterline, out in front of the face.
        let rw = |salt: f32| hash(k * 11.0 + salt, 4.4);
        let scale = (rise / 35.0).clamp(0.3, 1.0);
        let foot_high = (rise * lerp([0.1, 0.16], rw(0.1))).clamp(1.5, 5.5);
        let foot_top = water + lerp([1.0, 2.2], rw(0.2)) * scale;
        let foot_front = face_at(water + 1.0) - (2.5 + step + 2.0 * rw(0.3)) * scale;
        let foot_deep = (rise * 0.23).clamp(3.0, 8.0);
        // Where a strip of beach lies at its foot, slabs fallen from the
        // face lie on it instead.
        let beach = crate::coast::foot_beach(along);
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
                let s = face_at(water + 1.0) - (1.5 + 3.0 * rj(0.6)) * scale - size.z * 0.3;
                let (p, _) = point_at(curve, &alongs, along + (rj(0.7) - 0.5) * wide);
                let p = p + landward * s;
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
                    cuts: block_cuts(size, false, [None; 2], &rj),
                    stone: stone_of(warmth + (rj(1.1) - 0.5) * 0.2),
                    soil: 0.0,
                });
            }
        }
        if !narrow && beach <= 0.4 {
            let size = Vec3::new(wide * 1.3, foot_high, foot_deep);
            rocks.push(CoastRock {
                place: RockPlace::Foot,
                middle: place_at(foot_front + foot_deep * 0.5, foot_top - foot_high * 0.5),
                facing,
                turn: turn + (rw(0.6) - 0.5) * 30.0,
                lean: (rw(0.5) - 0.5) * 6.0,
                roll: (rw(0.7) - 0.5) * 6.0,
                size,
                cuts: block_cuts(size, false, [None; 2], &rw),
                stone: WET_STONE,
                soil: 0.0,
            });
        }
        // Rubble piled in front of it in places, partly in the water.
        let rr = |salt: f32| hash(k * 13.0 + salt, 2.7);
        let piled = (along / (rise * 0.8).max(4.0) + seed * 2.1).sin() + 0.5 * (rr(0.9) - 0.5);
        let pieces = if piled > 0.35 {
            2 + (rr(0.95) * 3.0) as usize
        } else {
            usize::from(rr(0.9) > 0.8)
        };
        for j in 0..pieces {
            let rj = |salt: f32| hash(k * 13.0 + j as f32 * 3.1 + salt, 2.7);
            let big = (1.2 + 4.0 * rj(0.1) * rj(0.2)) * scale.max(0.5);
            let s = foot_front - (0.5 + 5.0 * rj(0.4)) * scale;
            let (p, _) = point_at(curve, &alongs, along + (rj(0.3) - 0.5) * wide);
            let p = p + landward * s;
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
        along += wide * if narrow { 0.8 } else { 0.62 };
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
/// world (`x`, `z`): a ragged line, here at its front, there well back.
pub(crate) fn soil_edge(x: f32, z: f32) -> f32 {
    let t = x + 0.7 * z;
    (1.3 + 1.3 * (t * 0.41).sin() + 0.8 * (t * 1.37 + 0.7).sin()).clamp(0.0, 3.5)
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
) -> Option<SampleRect> {
    let tops: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top && r.soil != BARE)
        .collect();
    if tops.is_empty() {
        return None;
    }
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
    let mut changes = Vec::new();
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
                // From its front (toward the water) back.
                let from_front = half_d - rock.facing.dot(d);
                let rolled = half_w * rock.roll.to_radians().sin().abs();
                let soil = rock.soil.max(rock.top() + rolled + SOIL_OVER);
                let outside = (across - half_w).max(from_front - 2.0 * half_d);
                if from_front < 0.0 {
                    continue;
                }
                if outside <= 0.0 {
                    // The edge read at its front, straight out from here:
                    // read here, it came and went down the block, leaving
                    // a sample of soil standing alone in front of the
                    // rock (a step that held a character up).
                    let front = world + rock.facing * from_front;
                    if from_front >= soil_edge(front.x, front.y) {
                        over = Some(over.map_or(soil, |o| o.max(soil)));
                    } else {
                        let below = rock.top() - SOIL_CUT;
                        cut = Some(cut.map_or(below, |c| c.min(below)));
                    }
                } else if outside < SOIL_EASE {
                    let up = soil + SOIL_SLOPE * outside;
                    ease = Some(ease.map_or(up, |e| e.min(up)));
                    // Over a lower neighbour's top, sloping down to it: a
                    // step of two units between them stopped a character.
                    let down = soil - SOIL_SLOPE * outside;
                    fill = Some(fill.map_or(down, |f| f.max(down)));
                }
            }
            let new = match (over, cut, ease) {
                (Some(over), ..) => fill.map_or(over, |f| over.max(f)),
                (None, Some(cut), _) => here.min(cut),
                (None, None, Some(ease)) => here.min(ease),
                _ => continue,
            };
            if (new - here).abs() > 1e-4 {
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

#[cfg(test)]
#[path = "coast_rocks_tests.rs"]
mod tests;
