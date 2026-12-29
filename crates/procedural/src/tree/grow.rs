//! Grown trees ([`GrowthMethod::Grown`](super::recipe::GrowthMethod)):
//! limbs that compete for room in the crown, written from the published
//! space colonization algorithm (Runions, Lane and Prusinkiewicz, "Modeling
//! Trees with a Space Colonization Algorithm", 2007), not from any other
//! generator's code.
//!
//! Buds are scattered through the crown's shape (lumpy, with gaps). Each
//! bud draws the shoot nearest it; every shoot drawn by any grows one step
//! toward the average of its buds, turned a little up toward the light and
//! on along its own way, and a bud a shoot reaches is taken. So limbs fork
//! where the crown has room, crowd each other out where it hasn't, and no
//! two trees are alike. Small side shoots deep in the shade are then shed
//! (self-pruning), each limb is made as thick as the pipe model says
//! (Leonardo's rule), the zig-zag of the steps is smoothed out, and fine
//! twigs are set along the outer shoots.
//!
//! A broadleaf's trunk can leave its crown to a few main limbs
//! ([`Growth::scaffolds`]) and end in a fork of two or three, and a shoot
//! puts out side shoots only for its first few steps
//! ([`Growth::sprouting`]), so limbs fork on out near their ends instead
//! of old limbs sprouting long thin shoots deep in the crown. A crooked
//! limb keeps its bend for a while and then turns at an elbow.
//!
//! A conifer is grown the same way with its buds in tiers
//! ([`Growth::tiers`]): flat, uneven plates up the trunk, which stays the
//! leader to its top, with dead stubs left under the crown
//! ([`Growth::stubs`]).
//!
//! The result is an ordinary [`Skeleton`]: chains of the thickest way on
//! through each fork as limbs, the others as limbs growing on them, so the
//! mesher, leaves, levels of detail and stand-ins take it as they take a
//! tree grown in levels.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

use glam::{IVec3, Quat, Vec3};

use super::leaves::value_noise;
use super::recipe::{Growth, TreeRecipe};
use super::skeleton::{MAX_TURN, Skeleton, Stem, lengths_along, turned_at_most, variant_seed};
use crate::rng::Rng;

/// How much each step of a shoot adds to its cross-section, next to a
/// tip's one.
const ALONG: f32 = 0.1;

/// How high above the ground a shrub's [`Growth::stems`] leave its foot.
const SHRUB_FOOT: f32 = 0.1;
/// How deep under the soil a clump's ([`Growth::clump`]) foot is, as a
/// share of its ring's radius: its stems climb out of the soil across
/// the ring, and the foot they share stays hidden.
const CLUMP_DEPTH: f32 = 0.6;

/// The radius of the ring a clump's stems come up across.
fn clump_radius(recipe: &TreeRecipe) -> f32 {
    let growth = &recipe.growth;
    growth.clump.max(0.0) * growth.crown_width.max(0.0) * recipe.trunk.length.max(0.5)
}

/// The least angle a side shoot leaves its limb at, in degrees, and how
/// close to another shoot of the same point it may not grow.
const LEAST_FORK: f32 = 40.0;
const CROWDED: f32 = 24.0;

/// The most a tip turns in one step (degrees), where shoots sprout only
/// while young ([`Growth::sprouting`]).
const TIP_TURN: f32 = 22.0;

/// How often a crooked limb's tip takes a new bend, a step, and how
/// strong the most crooked limbs' bends are next to their buds' pull.
const ELBOWS: f32 = 0.12;
const BEND: f32 = 1.0;

/// How much of a tier's height its buds fill; the rest is the open air
/// between two whorls of boughs.
const TIER_THICKNESS: f32 = 0.4;

/// How much of `up` a tiered crown's lower and middle boughs take (the
/// top tiers take all of it).
const TIER_LOW_UP: f32 = 0.25;

/// The most shoots a tree grows, and the most steps it takes.
const MAX_NODES: usize = 24_000;
const MAX_STEPS: usize = 600;

/// One shoot of the growing tree: a point on its center line.
#[derive(Clone, Debug)]
struct Node {
    position: Vec3,
    /// Which way it grew (up for the trunk).
    direction: Vec3,
    children: Vec<usize>,
    /// Whether shoots may grow from it (not the bare trunk under the
    /// crown, nor a snapped end).
    growing: bool,
    /// The sum of its tips' cross-sections beyond it, in tip units (the
    /// pipe model's).
    area: f32,
    /// How much wood is beyond it: the shoots' steps, itself included.
    /// Its cross-section goes with it, so a limb thickens toward its base
    /// along its length as well as at each fork.
    wood: f32,
    /// Shed or snapped away: not part of the tree.
    gone: bool,
    /// Its limb snaps off here (a dead tree's).
    snapped: bool,
    /// The trunk runs through it, whatever else forks there.
    leader: bool,
    /// The bare trunk's own shape here (root flare, buttress skirt), a
    /// factor on the radius.
    shape: f32,
    /// The step it grew in (0 for the trunk's).
    born: u32,
    /// Which way its limb is bent here, kept from shoot to shoot until a
    /// new one is drawn: so a crooked limb runs straight a while, then
    /// turns at an elbow, as an oak's do.
    bend: Vec3,
}

/// The crown's shape: how far a point is from its middle, 1 on its
/// outline.
struct Envelope {
    bottom: f32,
    top: f32,
    width: f32,
    widest: f32,
    fullness: f32,
    lobes: f32,
    lobe_size: f32,
    seed: u64,
}

impl Envelope {
    fn new(recipe: &TreeRecipe, growth: &Growth, seed: u64) -> Self {
        let height = recipe.trunk.length.max(0.5);
        let bottom = growth.crown_base.clamp(0.0, 0.95) * height;
        Self {
            bottom,
            top: height,
            width: (growth.crown_width.max(0.02) * height).max(0.2),
            widest: growth.widest.clamp(0.0, 1.0),
            fullness: growth.fullness.clamp(0.6, 8.0),
            lobes: growth.lobes.clamp(0.0, 1.0),
            lobe_size: (growth.lobe_size * height).max(0.2),
            seed,
        }
    }

    /// How much of `up` a tiered crown's boughs take at height `y`: the
    /// lower and middle tiers lie nearly flat, only the top ones sweep up.
    fn rise(&self, y: f32) -> f32 {
        let share = ((y - self.bottom) / (self.top - self.bottom).max(1e-3)).clamp(0.0, 1.0);
        let t = ((share - 0.6) / 0.4).clamp(0.0, 1.0);
        TIER_LOW_UP + (1.0 - TIER_LOW_UP) * t * t * (3.0 - 2.0 * t)
    }

    /// The crown's half-width at height `y` (0 outside it).
    fn half_width(&self, y: f32) -> f32 {
        let span = (self.top - self.bottom).max(1e-3);
        let u = (y - self.bottom) / span;
        if !(0.0..=1.0).contains(&u) {
            return 0.0;
        }
        let w = self.widest;
        let off = if u < w {
            (w - u) / w.max(1e-3)
        } else {
            (u - w) / (1.0 - w).max(1e-3)
        };
        let p = self.fullness;
        // A superellipse's profile: 2 is an ellipse's.
        self.width * (1.0 - off.clamp(0.0, 1.0).powf(p)).max(0.0).powf(1.0 / p)
    }

    /// How far out of the crown's middle `point` is: under 1 inside, 1 on
    /// its (lumpy) outline. `axis` is where the trunk stands.
    fn depth(&self, point: Vec3, axis: Vec3) -> f32 {
        let half = self.half_width(point.y);
        if half <= 1e-4 {
            return f32::INFINITY;
        }
        let lumps = 1.0 + self.lobes * (value_noise(point / self.lobe_size, self.seed) - 0.5) * 1.2;
        let flat = Vec3::new(point.x - axis.x, 0.0, point.z - axis.z).length();
        flat / (half * lumps)
    }
}

/// The nodes that may grow, in cells `cell` units across, for finding the
/// nearest one to a bud.
struct Grid {
    cell: f32,
    cells: HashMap<IVec3, Vec<u32>>,
}

impl Grid {
    fn new(cell: f32) -> Self {
        Self {
            cell: cell.max(0.1),
            cells: HashMap::new(),
        }
    }

    fn key(&self, point: Vec3) -> IVec3 {
        (point / self.cell).floor().as_ivec3()
    }

    fn add(&mut self, index: usize, point: Vec3) {
        self.cells
            .entry(self.key(point))
            .or_default()
            .push(index as u32);
    }

    /// The nearest node to `point` within `reach` (not more than a cell)
    /// that `may_grow`, and how far it is; and how far the nearest node of
    /// any is.
    fn nearest(
        &self,
        nodes: &[Node],
        point: Vec3,
        reach: f32,
        may_grow: impl Fn(&Node, Vec3) -> bool,
    ) -> (Option<(usize, f32)>, f32) {
        let key = self.key(point);
        let mut best: Option<(usize, f32)> = None;
        let mut any = f32::INFINITY;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = self.cells.get(&(key + IVec3::new(dx, dy, dz))) else {
                        continue;
                    };
                    for &index in list {
                        let node = &nodes[index as usize];
                        let distance = node.position.distance(point);
                        any = any.min(distance);
                        if distance <= reach
                            && best.is_none_or(|(_, d)| distance < d)
                            && may_grow(node, point)
                        {
                            best = Some((index as usize, distance));
                        }
                    }
                }
            }
        }
        (best, any)
    }
}

/// The most a root flare or its buttresses take to fade (half their
/// height, [`foot_fade`]), in the trunk's radii: a real trunk's foot
/// swells within about its own thickness of the ground.
pub(super) const FOOT_RADII: f32 = 1.6;

/// How much of a root flare (or buttress) is left at height `h` over the
/// ground: all of it at the ground, a quarter at `height` and none from
/// twice that up, so the foot swells out of a column instead of the whole
/// bare trunk tapering like a cone (an exponential's long tail did).
pub(super) fn foot_fade(h: f32, height: f32) -> f32 {
    let t = (h.max(0.0) / (2.0 * height.max(0.05))).min(1.0);
    let left = 1.0 - t * t * (3.0 - 2.0 * t);
    left * left
}

/// `recipe` as tree number `variant` is built ([`Growth::variety`]): its
/// trunk a little longer or shorter against its crown, the crown starting
/// higher or lower and a little wider or narrower, the trunk leaning more
/// or less. The recipe itself when it asks for no variety or isn't grown.
pub(super) fn varied(recipe: &TreeRecipe, variant: u32) -> Cow<'_, TreeRecipe> {
    let variety = recipe.growth.variety.clamp(0.0, 1.0);
    if variety <= 0.0 || !recipe.growth.grown() {
        return Cow::Borrowed(recipe);
    }
    let seed = variant_seed(recipe.seed, variant);
    let mut rng = Rng::new(seed ^ 0x7A41_E700_0000_0000, 0);
    let mut built = recipe.clone();
    let mut by = |low: f32, high: f32| 1.0 + variety * rng.range(low, high);
    built.trunk.length *= by(-0.15, 0.15);
    built.growth.crown_width *= by(-0.15, 0.15);
    built.trunk.lean *= by(-0.7, 1.0);
    let crown = recipe.growth.crown_base + variety * rng.range(-0.08, 0.08);
    built.growth.crown_base = crown.clamp(0.02, 0.9);
    Cow::Owned(built)
}

/// Grows `recipe`'s tree number `variant` by space colonization.
pub fn grow(recipe: &TreeRecipe, variant: u32) -> Skeleton {
    let growth = &recipe.growth;
    let seed = variant_seed(recipe.seed, variant);
    let mut rng = Rng::new(seed, 0x6120_0000);
    let envelope = Envelope::new(recipe, growth, seed);
    let (mut nodes, base_end) = trunk(recipe, growth, &envelope, seed);
    let axis = nodes
        .iter()
        .rev()
        .find(|node| node.growing)
        .map_or(Vec3::ZERO, |node| node.position);
    let mut buds = scatter_buds(growth, &envelope, axis, &mut rng);
    colonize(recipe, &envelope, axis, &mut nodes, &mut buds);
    snap(recipe, &mut nodes, &mut rng);
    pipe_areas(&mut nodes);
    shed(growth, &envelope, axis, &mut nodes);
    pipe_areas(&mut nodes);
    let (mut stems, tip) = chains(recipe, growth, &nodes, base_end);
    clear_forks(&mut stems);
    // Leaves and twigs go on limbs up to a few times a shoot's tip thick.
    let leafy = tip * growth.leafy_below.max(1.0);
    stubs(growth, &envelope, &mut stems, seed);
    twigs(recipe, growth, &mut stems, leafy, seed);
    Skeleton {
        stems,
        base_end,
        leafy_below: Some(leafy),
    }
}

/// How far a shoot grows in one step, in units.
fn step_length(recipe: &TreeRecipe) -> f32 {
    (recipe.growth.step * recipe.trunk.length.max(0.5)).max(0.03)
}

/// The thinnest shoot's radius: just thick enough that the most detailed
/// copy meshes it.
fn thinnest(recipe: &TreeRecipe) -> f32 {
    (recipe.mesh.min_radius * 1.15).max(0.004)
}

/// The trunk from its sunk foot up to where the crown takes over (the
/// leader's height), as fixed nodes: the base's fine rings, then a node
/// every step. Returns them and the node where the base's fine rings end.
fn trunk(
    recipe: &TreeRecipe,
    growth: &Growth,
    envelope: &Envelope,
    seed: u64,
) -> (Vec<Node>, usize) {
    let trunk = &recipe.trunk;
    let mut rng = Rng::new(seed, 0);
    let length = trunk.length.max(0.5);
    let lean_side = rng.range(0.0, std::f32::consts::TAU);
    let up = Quat::from_axis_angle(
        Vec3::new(lean_side.cos(), 0.0, lean_side.sin()),
        trunk.lean.to_radians(),
    ) * Vec3::Y;
    let phases = [
        rng.range(0.0, std::f32::consts::TAU),
        rng.range(0.0, std::f32::consts::TAU),
    ];
    let wave = std::f32::consts::TAU / trunk.wobble_length.max(0.5);
    let wobble = |h: f32| {
        let grow = (h / length).min(1.0);
        trunk.wobble
            * grow
            * Vec3::new(
                (h * wave + phases[0]).sin(),
                0.0,
                (h * wave * 1.37 + phases[1]).sin(),
            )
    };
    let sink = trunk.sink.max(0.0);
    let crown = envelope.bottom;
    // The leader runs on up into the crown as one trunk; one with a few
    // main limbs forks higher or lower, tree by tree.
    let forks_at = if growth.scaffolds > 0 {
        Rng::new(seed ^ 0x70F0_0000_0000_0000, 0).range(0.65, 1.35)
    } else {
        1.0
    };
    // A shrub's stems leave just above the ground, under its crown; a
    // clump's from a foot hidden in the soil.
    let top = if growth.stems > 0 && growth.clump > 0.0 {
        -(clump_radius(recipe) * CLUMP_DEPTH).min(sink * 0.5)
    } else if growth.stems > 0 {
        SHRUB_FOOT.min(length * 0.5)
    } else {
        (crown + growth.leader.clamp(0.0, 1.0) * forks_at * (envelope.top - crown))
            .clamp(crown.max(0.3), length * 0.98)
    };
    // (a clump's foot is all under the soil: its base is the lower part
    // of it, hidden too)
    let (base_top, has_base) = if top > 0.0 {
        let base_top = recipe.mesh.base_height.min(top * 0.8);
        (base_top, base_top > 0.0)
    } else {
        (top - (top + sink) * 0.3, top > -sink)
    };
    let mut heights = Vec::new();
    let mut base_end = 0;
    if has_base {
        let spacing = recipe.mesh.base_ring_spacing.max(0.05);
        let n = ((base_top + sink) / spacing).ceil().clamp(1.0, 96.0) as usize;
        heights.extend((0..n).map(|k| -sink + (base_top + sink) * k as f32 / n as f32));
        base_end = n;
    }
    let from = if base_end > 0 { base_top } else { -sink };
    let step = step_length(recipe);
    let n = ((top - from) / step).ceil().max(1.0) as usize;
    heights.extend((0..=n).map(|k| from + (top - from) * k as f32 / n as f32));
    // The root flare is over within the bare trunk's lower third, however
    // low the crown starts, and within a few of the trunk's own radii, so
    // a short trunk isn't a cone (a recipe saved with a tall flare too).
    let flare_height = trunk
        .flare_height
        .max(0.1)
        .min((crown * 0.3).max(0.3))
        .min(trunk.radius.max(0.05) * FOOT_RADII);
    let scaffolds = scaffold_heights(growth, crown, top, step, seed);
    let nodes = heights
        .iter()
        .enumerate()
        .map(|(k, &h)| {
            let flare = 1.0 + trunk.flare * foot_fade(h, flare_height);
            let under = if sink > 0.0 {
                (-h / sink).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let skirt = 1.0 + trunk.root_spread.max(0.0) * under * under;
            Node {
                position: up * h + wobble(h.max(0.0)),
                direction: up,
                children: if k + 1 < heights.len() {
                    vec![k + 1]
                } else {
                    Vec::new()
                },
                // Shoots grow from the trunk within the crown (only where
                // its main limbs leave it, when it has a few).
                growing: h >= crown - step * 0.5
                    && (scaffolds.is_empty()
                        || k + 1 == heights.len()
                        || scaffolds.iter().any(|&s| (s - h).abs() < step * 0.5)),
                area: 0.0,
                wood: 0.0,
                gone: false,
                snapped: false,
                // A crown in tiers is a conifer's: its trunk is the
                // leader to its top, however stout a bough beside it.
                leader: growth.tiers > 0,
                // A bare trunk narrows a little on its way up.
                shape: flare * skirt * (1.0 + 0.14 * (1.0 - (h / top).clamp(0.0, 1.0))),
                born: 0,
                bend: Vec3::ZERO,
            }
        })
        .collect();
    (nodes, base_end)
}

/// Where on the trunk its [`Growth::scaffolds`] main limbs leave it,
/// between the crown's bottom and the trunk's top: about evenly spaced up
/// it, each a little off by the seed, and one more or fewer by it (none,
/// when it has no few).
fn scaffold_heights(growth: &Growth, crown: f32, top: f32, step: f32, seed: u64) -> Vec<f32> {
    if growth.scaffolds == 0 {
        return Vec::new();
    }
    let mut rng = Rng::new(seed ^ 0x5CAF_F01D_0000_0000, 0);
    // One more or fewer, tree by tree.
    let count = (growth.scaffolds.min(12) as usize + rng.below(3))
        .saturating_sub(1)
        .max(1);
    let span = (top - crown).max(step);
    let gap = span / count as f32;
    (0..count)
        .map(|k| {
            let h = crown + gap * (k as f32 + rng.range(0.15, 0.85));
            // On a node: the trunk has one a step.
            h.min(top - step)
        })
        .collect()
}

/// The buds the limbs grow toward: spread through the crown, left out in
/// its gaps.
fn scatter_buds(growth: &Growth, envelope: &Envelope, axis: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let count = growth.buds.clamp(50, 20_000) as usize;
    let gaps = growth.gaps.clamp(0.0, 0.95);
    let gap_size = (envelope.width * 0.35).max(1.0);
    let reach = envelope.width * (1.0 + envelope.lobes * 0.6);
    let tiers = tiers(growth, envelope, rng);
    let mut buds = Vec::with_capacity(count);
    for _ in 0..count * 40 {
        if buds.len() == count {
            break;
        }
        if tiers.is_empty() {
            let point = Vec3::new(
                axis.x + rng.range(-reach, reach),
                rng.range(envelope.bottom, envelope.top),
                axis.z + rng.range(-reach, reach),
            );
            if envelope.depth(point, axis) > 1.0 {
                continue;
            }
            if gaps > 0.0 && value_noise(point / gap_size, envelope.seed ^ 0x6A95) < gaps * 0.7 {
                continue;
            }
            buds.push(point);
            continue;
        }
        // In tiers, a bud is in its tier's plate: flat plates of boughs
        // with air between.
        let tier = &tiers[rng.below(tiers.len())];
        let half = envelope.half_width(tier.height) * tier.extent;
        let flat = Vec3::new(rng.range(-half, half), 0.0, rng.range(-half, half));
        let out = flat.length() / half.max(1e-3);
        let level = Vec3::new(axis.x, tier.height, axis.z) + flat + tier.aside * half;
        if out > 1.0 || envelope.depth(level, axis) > 1.0 {
            continue;
        }
        if gaps > 0.0 && value_noise(level / gap_size, envelope.seed ^ 0x6A95) < gaps * 0.7 {
            continue;
        }
        // A bough sags on its way out and turns up at its end.
        let up = growth.up.max(0.0) * envelope.rise(tier.height);
        let sag = half * out * (up * 2.0 * out - growth.droop.max(0.0));
        let within = rng.range(-0.5, 0.5) * tier.thickness;
        buds.push(Vec3::new(
            level.x,
            (level.y + sag + within).max(0.3),
            level.z,
        ));
    }
    buds
}

/// One plate of a tiered crown's buds.
struct Tier {
    /// Its height on the trunk, in units.
    height: f32,
    /// How thick it is, in units.
    thickness: f32,
    /// How far out it goes, as a share of the crown's width there.
    extent: f32,
    /// How far to one side its middle is, as a share of its own width.
    aside: Vec3,
}

/// A tiered crown's plates, lowest first (none when it isn't in tiers).
/// No two are alike: a year's whorl is a little higher or lower, longer
/// or shorter, and heavier on one side than the next.
fn tiers(growth: &Growth, envelope: &Envelope, rng: &mut Rng) -> Vec<Tier> {
    let count = growth.tiers.min(64) as usize;
    let uneven = growth.lobes.clamp(0.0, 1.0);
    let gap = (envelope.top - envelope.bottom) / count.max(1) as f32;
    (0..count)
        .map(|tier| {
            let turn = rng.range(0.0, std::f32::consts::TAU);
            Tier {
                height: envelope.bottom + gap * (tier as f32 + 0.5 + rng.range(-0.4, 0.4) * uneven),
                thickness: gap * TIER_THICKNESS * rng.range(0.7, 1.3),
                extent: 1.0 - rng.range(0.0, 0.5) * uneven,
                aside: Vec3::new(turn.cos(), 0.0, turn.sin()) * rng.range(0.0, 0.6) * uneven,
            }
        })
        .collect()
}

/// Grows shoots toward the buds until none is left to reach or nothing
/// grows.
fn colonize(
    recipe: &TreeRecipe,
    envelope: &Envelope,
    axis: Vec3,
    nodes: &mut Vec<Node>,
    buds: &mut Vec<Vec3>,
) {
    let growth = &recipe.growth;
    let height = recipe.trunk.length.max(0.5);
    let step = step_length(recipe);
    let reach = (growth.reach * height).max(step * 2.0);
    let kill = (growth.kill * height).clamp(step * 0.5, reach * 0.9);
    let mut grid = Grid::new(reach);
    for (index, node) in nodes.iter().enumerate() {
        if node.growing {
            grid.add(index, node.position);
        }
    }
    let width = envelope.width.max(1e-3);
    // The leader of a crown in tiers keeps on straight up, whatever
    // pulls at it.
    let trunk_top = nodes.len() - 1;
    let upright = growth.tiers > 0;
    let sprouting = growth.sprouting;
    let one_limb_each = growth.scaffolds > 0;
    // A tip grows toward the buds ahead of it (it can't turn back); a
    // shoot behind one puts out side shoots for its first few steps only.
    let may_grow = |node: &Node, bud: Vec3, now: u32| {
        if sprouting == 0 {
            return true;
        }
        if node.children.is_empty() {
            (bud - node.position).dot(node.direction) > 0.0
        } else if one_limb_each && node.shape > 0.0 {
            // Each of a trunk's few main limbs is one limb.
            node.children.len() < 2
        } else {
            now - node.born <= sprouting
        }
    };
    if (growth.scaffolds > 0 || growth.stems > 0) && !upright {
        let ring = if growth.stems > 0 {
            clump_radius(recipe)
        } else {
            0.0
        };
        fork_top(
            nodes,
            trunk_top,
            step,
            (growth.stems, ring),
            envelope.seed,
            &mut grid,
        );
    }
    for now in 0..MAX_STEPS as u32 {
        if buds.is_empty() || nodes.len() >= MAX_NODES {
            break;
        }
        // Each bud's nearest shoot within reach; a bud a shoot has reached
        // is taken.
        // (the sum of the ways to its buds, how many, the way to its
        // nearest bud and how far that is)
        let mut pulls: HashMap<usize, (Vec3, u32, Vec3, f32)> = HashMap::new();
        buds.retain(
            |&bud| match grid.nearest(nodes, bud, reach, |n, b| may_grow(n, b, now)) {
                (_, any) if any < kill => false,
                (Some((index, distance)), _) => {
                    let way = (bud - nodes[index].position).normalize_or_zero();
                    let pull = pulls
                        .entry(index)
                        .or_insert((Vec3::ZERO, 0, way, f32::INFINITY));
                    pull.0 += way;
                    pull.1 += 1;
                    if distance < pull.3 {
                        pull.2 = way;
                        pull.3 = distance;
                    }
                    true
                }
                (None, _) => true,
            },
        );
        if pulls.is_empty() {
            break;
        }
        // In a fixed order, so the same recipe grows the same tree.
        let mut pulls: Vec<(usize, (Vec3, u32, Vec3, f32))> = pulls.into_iter().collect();
        pulls.sort_by_key(|(index, _)| *index);
        let mut grew = false;
        for (index, (sum, count, nearest, _)) in pulls {
            // Buds all round a shoot (a trunk inside its crown) pull it
            // nowhere on average: it grows toward the nearest instead.
            let pull = if sum.length() < count as f32 * 0.35 {
                nearest
            } else {
                sum.normalize_or_zero()
            };
            let Some(pull) = pull.try_normalize() else {
                continue;
            };
            let node = &nodes[index];
            let out =
                Vec3::new(node.position.x - axis.x, 0.0, node.position.z - axis.z).length() / width;
            // A tip carries on along its own way; a shoot from a limb's
            // side strikes out toward its buds.
            let tip = node.children.is_empty();
            let own = if tip {
                growth.straightness.max(0.0)
            } else {
                0.0
            };
            // Bent this way and that as it goes: a tip keeps its limb's
            // bend for a few steps, then (now and then) takes a new one,
            // an elbow; a side shoot strikes out with one of its own.
            let crooked = growth.crooked.clamp(0.0, 1.0);
            let new_shoot = nodes.len();
            let mut draw = Rng::new(envelope.seed ^ 0xE1B0_0000_0000_0000, new_shoot as u64);
            let bend = if crooked <= 0.0 {
                Vec3::ZERO
            } else if tip && node.bend != Vec3::ZERO && draw.unit() > ELBOWS {
                node.bend
            } else {
                let around = draw.range(0.0, std::f32::consts::TAU);
                let height = draw.range(-1.0, 1.0);
                let flat = (1.0 - height * height).sqrt();
                Vec3::new(flat * around.cos(), height, flat * around.sin())
                    * (crooked * draw.range(0.4, 1.0) * BEND)
            };
            let leads = upright && tip && (index == trunk_top || node.leader);
            let direction = if leads {
                (pull * 0.3 + bend * 0.25 + Vec3::Y * 1.5 + node.direction * own)
                    .normalize_or(Vec3::Y)
            } else {
                // (a tiered crown's lower boughs reach up less)
                let up = if upright {
                    growth.up * envelope.rise(node.position.y)
                } else {
                    growth.up
                };
                // Out from the middle, for a shrub's fan of stems.
                let away = Vec3::new(node.position.x - axis.x, 0.0, node.position.z - axis.z)
                    .normalize_or_zero();
                (pull
                    + bend
                    + Vec3::Y * up
                    + node.direction * own
                    + away * growth.fan.max(0.0)
                    + Vec3::NEG_Y * growth.droop.max(0.0) * out.min(1.5))
                .normalize_or(pull)
            };
            // A side shoot leaves its limb at an angle, and not where
            // another already grows: none hugs the limb it's on. A young
            // shoot's tip turns only a little a step, so it never curls
            // back on itself.
            let direction = if tip {
                if sprouting > 0 && !leads {
                    turned_at_most(node.direction, direction, TIP_TURN.to_radians())
                } else {
                    direction
                }
            } else {
                let along = direction.dot(node.direction);
                let across = (direction - node.direction * along).normalize_or_zero();
                if across == Vec3::ZERO {
                    continue;
                }
                let least = LEAST_FORK.to_radians();
                if along > least.cos() {
                    node.direction * least.cos() + across * least.sin()
                } else {
                    direction
                }
            };
            if node
                .children
                .iter()
                .any(|&child| nodes[child].direction.dot(direction) > CROWDED.to_radians().cos())
            {
                continue;
            }
            let position = node.position + direction * step;
            // Not into the ground, nor again where this shoot has grown.
            if position.y < 0.2
                || node.children.iter().any(|&child| {
                    nodes[child].position.distance_squared(position) < (step * 0.3).powi(2)
                })
            {
                continue;
            }
            let new = nodes.len();
            nodes[index].children.push(new);
            nodes.push(Node {
                position,
                direction,
                children: Vec::new(),
                growing: true,
                area: 0.0,
                wood: 0.0,
                gone: false,
                snapped: false,
                leader: leads,
                shape: 0.0,
                born: now + 1,
                bend,
            });
            grid.add(new, position);
            grew = true;
        }
        if !grew {
            break;
        }
    }
}

/// A trunk with a few main limbs ends in a fork of two or three as
/// stout as each other (which, by the seed), leaning out from its top
/// each its own way, instead of carrying on as one leader; a shrub's
/// ([`Growth::stems`]) in its many stems from just above the ground, or
/// a clump's across a ring of `stems.1` radius round its buried foot.
fn fork_top(
    nodes: &mut Vec<Node>,
    top: usize,
    step: f32,
    (stems, ring): (u32, f32),
    seed: u64,
    grid: &mut Grid,
) {
    let mut rng = Rng::new(seed ^ 0xF0F4_0000_0000_0000, 0);
    let more = rng.below(2);
    // A shrub's stems, one more or fewer, fan out wider and lower.
    let (arms, leans) = if stems > 0 {
        (
            (stems.min(24) as usize + more * 2).saturating_sub(1).max(2),
            (22.0_f32, 55.0_f32),
        )
    } else {
        (2 + more, (25.0, 42.0))
    };
    let up = nodes[top].direction;
    let side = up.any_orthogonal_vector().normalize();
    let turn = rng.range(0.0, std::f32::consts::TAU);
    for k in 0..arms {
        let around =
            turn + std::f32::consts::TAU * (k as f32 + rng.range(-0.15, 0.15)) / arms as f32;
        let out = Quat::from_axis_angle(up, around) * side;
        let lean = rng.range(leans.0, leans.1).to_radians();
        let direction = (up * lean.cos() + out * lean.sin()).normalize();
        // A clump's stem comes up out of the soil somewhere across the
        // ring, nearer or farther out, not all on its edge.
        let foot = if ring > 0.0 {
            out * ring * rng.range(0.35, 1.0) + up * (ring * CLUMP_DEPTH + SHRUB_FOOT)
        } else {
            Vec3::ZERO
        };
        let position = nodes[top].position + foot + direction * step;
        let new = nodes.len();
        nodes[top].children.push(new);
        nodes.push(Node {
            position,
            direction,
            children: Vec::new(),
            growing: true,
            area: 0.0,
            wood: 0.0,
            gone: false,
            snapped: false,
            leader: false,
            shape: 0.0,
            born: 0,
            bend: Vec3::ZERO,
        });
        grid.add(new, position);
    }
}

/// The children of a node still on the tree.
fn living(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> + '_ {
    nodes[index]
        .children
        .iter()
        .copied()
        .filter(|&child| !nodes[child].gone)
}

/// Each node's sum of its tips' cross-sections beyond it (a tip counts
/// one). Children always come after their parents.
fn pipe_areas(nodes: &mut [Node]) {
    for index in (0..nodes.len()).rev() {
        if nodes[index].gone {
            continue;
        }
        let beyond: f32 = living(nodes, index).map(|child| nodes[child].area).sum();
        nodes[index].area = if beyond > 0.0 { beyond } else { 1.0 };
        let wood: f32 = living(nodes, index).map(|child| nodes[child].wood).sum();
        // A tip counts one; each step of a shoot adds a little, so a limb
        // also thickens along its own length (the bare trunk under the
        // crown has its own shape for that).
        let bare = nodes[index].shape > 0.0 && !nodes[index].growing;
        nodes[index].wood = if wood <= 0.0 {
            1.0
        } else if bare {
            wood
        } else {
            wood + ALONG
        };
    }
}

/// The child a limb carries on through: the one with the most beyond it.
fn leading_child(nodes: &[Node], index: usize) -> Option<usize> {
    living(nodes, index).max_by(|&a, &b| {
        (nodes[a].leader, nodes[a].area)
            .partial_cmp(&(nodes[b].leader, nodes[b].area))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// Marks `index` and everything beyond it gone.
fn remove(nodes: &mut [Node], index: usize) {
    let mut stack = vec![index];
    while let Some(i) = stack.pop() {
        nodes[i].gone = true;
        stack.extend(nodes[i].children.iter().copied());
    }
}

/// A dead tree's limbs snap off: each side limb at its first level's
/// `broken` share, somewhere along it, and the trunk's top when the
/// trunk is broken.
fn snap(recipe: &TreeRecipe, nodes: &mut [Node], rng: &mut Rng) {
    let share = recipe
        .levels
        .first()
        .map_or(0.0, |level| level.broken)
        .clamp(0.0, 1.0);
    if share <= 0.0 && !recipe.trunk.broken {
        return;
    }
    pipe_areas(nodes);
    for index in 0..nodes.len() {
        if nodes[index].gone {
            continue;
        }
        let lead = leading_child(nodes, index);
        let sides: Vec<usize> = living(nodes, index).filter(|&c| Some(c) != lead).collect();
        for side in sides {
            // Big limbs only: twigs simply fall.
            if nodes[side].area < 2.0 || rng.unit() >= share {
                continue;
            }
            // Walk out along it a way, then snap it there.
            let mut at = side;
            let steps = rng.below(10) + 4;
            for _ in 0..steps {
                match leading_child(nodes, at) {
                    Some(next) => at = next,
                    None => break,
                }
            }
            let beyond: Vec<usize> = nodes[at].children.clone();
            for child in beyond {
                remove(nodes, child);
            }
            nodes[at].snapped = true;
        }
    }
    if recipe.trunk.broken {
        // The leader snaps at about four fifths of its height.
        let height = nodes
            .iter()
            .filter(|n| !n.gone)
            .map(|n| n.position.y)
            .fold(0.0, f32::max);
        let mut at = 0;
        while let Some(next) = leading_child(nodes, at) {
            at = next;
            // The trunk still runs this way once what's beyond is gone.
            nodes[at].leader = true;
            if nodes[at].position.y > height * 0.8 {
                break;
            }
        }
        let beyond: Vec<usize> = nodes[at].children.clone();
        if !beyond.is_empty() {
            for child in beyond {
                remove(nodes, child);
            }
            nodes[at].snapped = true;
        }
    }
}

/// Self-pruning: small side shoots deep in the crown, where little light
/// reaches, are shed, so the big limbs stand clean.
fn shed(growth: &Growth, envelope: &Envelope, axis: Vec3, nodes: &mut [Node]) {
    let prune = growth.prune.clamp(0.0, 1.0);
    if prune <= 0.0 {
        return;
    }
    // The fewest tips a side shoot needs to be kept, deepest in the crown.
    let fewest = 1.0 + prune * 14.0;
    // How far out of the crown's middle each shoot's farthest tip gets:
    // a shoot that reaches the light is kept wherever it starts.
    let mut reached: Vec<f32> = nodes
        .iter()
        .map(|node| envelope.depth(node.position, axis).min(1.0))
        .collect();
    for index in (0..nodes.len()).rev() {
        if nodes[index].gone {
            continue;
        }
        for child in living(nodes, index) {
            reached[index] = reached[index].max(reached[child]);
        }
    }
    for index in 0..nodes.len() {
        if nodes[index].gone {
            continue;
        }
        let lead = leading_child(nodes, index);
        let sides: Vec<usize> = living(nodes, index).filter(|&c| Some(c) != lead).collect();
        for side in sides {
            let depth = reached[side];
            // Short of the crown's outside, a shoot needs many tips to be
            // kept; one that reaches the light is kept whatever its size.
            let shade = (1.0 - depth / (0.5 + 0.45 * prune)).clamp(0.0, 1.0);
            let needed = 1.0 + (fewest - 1.0) * shade;
            // Small next to the limb it grows on.
            let small = nodes[side].area < nodes[index].area * (0.1 + 0.25 * prune);
            if small && nodes[side].area < needed {
                remove(nodes, side);
            }
        }
    }
}

/// The tree's nodes as limbs: from the trunk, each limb carries on through
/// the fork with the most beyond it; the other forks start limbs of their
/// own, one level on. Each is smoothed, made as thick as the pipe model
/// says, and evened out into rings about a segment apart.
fn chains(
    recipe: &TreeRecipe,
    growth: &Growth,
    nodes: &[Node],
    base_end: usize,
) -> (Vec<Stem>, f32) {
    let exponent = growth.exponent.clamp(1.5, 4.0);
    let thinnest = thinnest(recipe);
    // The pipe radius in tip units, then scaled so the trunk at the
    // ground is the recipe's.
    // The pipe model (Leonardo's rule) on the wood beyond each point: a
    // limb's cross-section, to the power, is the sum of its forks' and
    // grows along its own length, so limbs are stout at the trunk and thin
    // evenly to their twigs.
    // (a clump's foot, under the soil, where its stems fork from it)
    let ground = nodes
        .iter()
        .position(|node| node.position.y >= 0.0 || node.children.len() > 1)
        .unwrap_or(0);
    let trunk_radius = recipe.trunk.radius.max(0.01);
    let root = nodes[ground].wood.max(1.0);
    // A real tree has a hundred times the tips, so by the rule alone these
    // shoots would end as thick as fingers: toward the tips (not at the
    // big limbs, which keep the rule's stoutness) they're thinned on, to
    // end as fine as the thinnest limb meshed.
    let rule = |share: f32| trunk_radius * share.powf(1.0 / exponent);
    let tip_share = (1.0 / root).min(0.5);
    let fine = (thinnest * 1.2 / rule(tip_share)).min(1.0);
    let radius_of = |index: usize| {
        let node = &nodes[index];
        let share = (node.wood / root).clamp(tip_share, 1.0);
        let toward_tip = (share.ln() / tip_share.ln()).clamp(0.0, 1.0);
        // (a grown shoot has no shape of its own: 0)
        let shape = if node.shape > 0.0 { node.shape } else { 1.0 };
        (rule(share) * fine.powf(toward_tip.powi(3))).max(thinnest) * shape
    };
    let mut stems: Vec<Stem> = Vec::new();
    // (first node, the limb it grows on and the node it grows from there)
    let mut queue: VecDeque<(usize, Option<(usize, usize)>)> = VecDeque::new();
    queue.push_back((0, None));
    // Where each limb's nodes are among its points, for the limbs on it.
    let mut placed: Vec<Vec<(usize, f32)>> = Vec::new();
    while let Some((first, on)) = queue.pop_front() {
        let mut chain = Vec::new();
        if let Some((_, from)) = on {
            chain.push(from);
        }
        let mut at = first;
        loop {
            chain.push(at);
            match leading_child(nodes, at) {
                Some(next) => at = next,
                None => break,
            }
        }
        let index = stems.len();
        let trunk = on.is_none();
        let mut points: Vec<Vec3> = chain.iter().map(|&n| nodes[n].position).collect();
        let mut radii: Vec<f32> = chain.iter().map(|&n| radius_of(n)).collect();
        let level;
        let mut parent = None;
        let mut cap = f32::INFINITY;
        if let Some((stem, from)) = on {
            // It starts on its parent's (smoothed) center line, as thick
            // as its own first shoot.
            let t = placed[stem]
                .iter()
                .find(|(node, _)| *node == from)
                .map_or(0.0, |(_, t)| *t);
            let (point, _, parent_radius) = stems[stem].at(t);
            points[0] = point;
            cap = parent_radius * 0.9;
            // On a limb already as fine as wood gets: none finer grows.
            if cap < thinnest {
                continue;
            }
            radii[0] = radii[1].min(cap);
            level = stems[stem].level + 1;
            parent = Some((stem, t));
        } else {
            level = 0;
        }
        for radius in &mut radii {
            *radius = radius.min(cap);
        }
        // The trunk's own nodes stay put: its base's rings are where the
        // mesher expects them.
        let fixed = if trunk {
            chain
                .iter()
                .position(|&n| nodes[n].shape <= 1.0)
                .unwrap_or(chain.len())
                .max(base_end + 1)
        } else {
            1
        };
        smooth(&mut points, fixed, 4);
        let along = lengths_along(&points);
        let length = along.last().copied().unwrap_or(0.0).max(1e-6);
        // Where each node is along it, for the limbs growing from it.
        let node_t: Vec<(usize, f32)> = chain
            .iter()
            .zip(&along)
            .map(|(&node, &a)| (node, a / length))
            .collect();
        // Evened out into rings about a segment apart (the trunk's fixed
        // part kept as it is).
        let (points, radii) = resample(&points, &radii, fixed, recipe.mesh.segment_length.max(0.1));
        let points = gentle(points, fixed);
        if points.len() < 2 {
            continue;
        }
        let broken = nodes[*chain.last().unwrap_or(&0)].snapped;
        let v_start = parent.map_or(0.0, |(stem, t): (usize, f32)| {
            stems[stem].v_start + stems[stem].length() * t
        });
        stems.push(Stem::new(
            level, parent, points, radii, v_start, broken, cap,
        ));
        // The forks off this limb, as limbs of their own.
        for (k, &node) in chain.iter().enumerate() {
            if !trunk && k == 0 {
                continue;
            }
            let lead = leading_child(nodes, node);
            for child in living(nodes, node) {
                if Some(child) != lead {
                    queue.push_back((child, Some((index, node))));
                }
            }
        }
        placed.push(node_t);
    }
    // A shoot's tip: one step of wood.
    let tip = (rule(tip_share) * fine).max(thinnest);
    (stems, tip)
}

/// Smooths the zig-zag of the growth steps out of a limb's center line,
/// keeping its first `fixed` points and its tip where they are.
fn smooth(points: &mut [Vec3], fixed: usize, passes: usize) {
    let n = points.len();
    if n < 3 {
        return;
    }
    for _ in 0..passes {
        let before = points.to_vec();
        for k in fixed.max(1)..n - 1 {
            points[k] = before[k] * 0.5 + (before[k - 1] + before[k + 1]) * 0.25;
        }
    }
}

/// `points` with no turn at any of them sharper than the mesher's tubes
/// take without folding ([`MAX_TURN`]), each segment keeping its length;
/// the first `fixed` are left where they are.
fn gentle(mut points: Vec<Vec3>, fixed: usize) -> Vec<Vec3> {
    let limit = MAX_TURN.to_radians();
    for k in fixed.max(1)..points.len().saturating_sub(1) {
        let before = (points[k] - points[k - 1]).normalize_or(Vec3::Y);
        let after = points[k + 1] - points[k];
        let turned = turned_at_most(before, after.normalize_or(before), limit);
        let moved = points[k] + turned * after.length() - points[k + 1];
        if moved.length_squared() > 1e-10 {
            // What's beyond goes with it.
            for point in &mut points[k + 1..] {
                *point += moved;
            }
        }
    }
    points
}

/// `points` (and their radii) evened out to about `spacing` apart after
/// the first `fixed`, kept as they are; its tip kept.
fn resample(points: &[Vec3], radii: &[f32], fixed: usize, spacing: f32) -> (Vec<Vec3>, Vec<f32>) {
    let fixed = fixed.clamp(1, points.len());
    let mut out_points: Vec<Vec3> = points[..fixed].to_vec();
    let mut out_radii: Vec<f32> = radii[..fixed].to_vec();
    let rest = &points[fixed - 1..];
    let rest_radii = &radii[fixed - 1..];
    if rest.len() < 2 {
        return (out_points, out_radii);
    }
    let along = lengths_along(rest);
    let length = *along.last().unwrap_or(&0.0);
    if length <= 1e-5 {
        return (out_points, out_radii);
    }
    // At least two segments, and none shorter than about the limb is
    // thick (its rings would overlap where it bends).
    let thick = rest_radii[0] * 1.5;
    let segments = ((length / spacing.max(thick)).round() as usize).clamp(1, 64);
    let segments = if length > thick * 2.0 {
        segments.max(2)
    } else {
        segments
    };
    let mut i = 0;
    for s in 1..=segments {
        let target = length * s as f32 / segments as f32;
        while i + 2 < along.len() && along[i + 1] < target {
            i += 1;
        }
        let span = (along[i + 1] - along[i]).max(1e-6);
        let f = ((target - along[i]) / span).clamp(0.0, 1.0);
        out_points.push(rest[i].lerp(rest[i + 1], f));
        out_radii.push(rest_radii[i] + (rest_radii[i + 1] - rest_radii[i]) * f);
    }
    (out_points, out_radii)
}

/// How far along a thick limb, in its parent's radii, it is clear of the
/// limb it grows on: a limb that hugs its parent further than this (it left
/// at a narrow angle, or turned up at once) runs glued along the parent's
/// side with a sliver of sky between them (Paul's hand test, 2026-12-23).
const FORK_CLEAR: f32 = 2.5;
/// The most [`clear_forks`] turns a limb out, in radians.
const FORK_TURN: f32 = 0.35;

/// Turns each thick limb (and everything on it) out about its base, away
/// from the limb it grows on, until its surface is clear of the parent's
/// within [`FORK_CLEAR`] of the parent's radii, as far as [`FORK_TURN`].
fn clear_forks(stems: &mut [Stem]) {
    for index in 1..stems.len() {
        let Some((parent, t)) = stems[index].parent else {
            continue;
        };
        let (_, axis, parent_radius) = stems[parent].at(t);
        let stem = &stems[index];
        if stem.radii[0] < parent_radius * 0.35 || stem.points.len() < 2 {
            continue;
        }
        let base = stem.points[0];
        let reach = FORK_CLEAR * parent_radius;
        let k = stem
            .along
            .iter()
            .position(|&along| along >= reach)
            .unwrap_or(stem.points.len() - 1);
        let to = stem.points[k] - base;
        let forward = to.dot(axis);
        let lateral = to - axis * forward;
        let need = parent_radius + stem.radii[k] * 1.1;
        let (side, length) = (lateral.length(), to.length());
        if side >= need || side < 1e-5 || length <= need {
            continue;
        }
        let now = side.atan2(forward);
        let wanted = need.atan2((length * length - need * need).sqrt());
        let turn = (wanted - now).clamp(0.0, FORK_TURN);
        let Some(hinge) = axis.cross(lateral).try_normalize() else {
            continue;
        };
        let rotation = Quat::from_axis_angle(hinge, turn);
        // It and the limbs on it: each comes after the limb it grows on.
        let mut moved = vec![false; stems.len()];
        moved[index] = true;
        for other in index..stems.len() {
            if let Some((on, _)) = stems[other].parent
                && moved[on]
            {
                moved[other] = true;
            }
            if moved[other] {
                for point in &mut stems[other].points {
                    *point = base + rotation * (*point - base);
                }
            }
        }
    }
}

/// Dead stubs on the bare trunk under the crown: what's left of the
/// boughs the tree shed as it grew up, snapped off short.
fn stubs(growth: &Growth, envelope: &Envelope, stems: &mut Vec<Stem>, seed: u64) {
    let count = growth.stubs.min(40) as usize;
    if count == 0 || stems.is_empty() {
        return;
    }
    let mut rng = Rng::new(seed ^ 0x57B5_0000_0000_0000, 0);
    let total = stems[0].length();
    let mut roll = rng.range(0.0, std::f32::consts::TAU);
    let mut made = 0;
    for _ in 0..count * 8 {
        if made == count {
            break;
        }
        // (about how far up the trunk the crown starts)
        let t = rng.range(0.0, (envelope.bottom * 1.1 / total.max(1e-3)).min(1.0));
        let (base, up, radius) = stems[0].at(t);
        // The upper half of the bare trunk: lower down they have long
        // since rotted off.
        if base.y < envelope.bottom * 0.45 || base.y > envelope.bottom - radius {
            continue;
        }
        // A broadleaf's limbs rose from its trunk.
        let rise = if growth.tiers > 0 {
            0.0
        } else {
            rng.range(0.4, 1.1)
        };
        roll += 137.5f32.to_radians() + rng.range(-0.5, 0.5);
        let side = Quat::from_axis_angle(up, roll) * up.any_orthonormal_vector();
        let out = (side + up * (rng.range(-0.15, 0.45) + rise)).normalize();
        // A conifer's are thin twigs of dead boughs; a broadleaf's, the
        // short stout stumps of limbs it lost.
        let (length, thick) = if growth.tiers > 0 {
            (radius * rng.range(1.6, 4.5), radius * rng.range(0.1, 0.2))
        } else {
            (radius * rng.range(0.6, 1.3), radius * rng.range(0.16, 0.28))
        };
        let thick = thick.max(0.02);
        // Out from the trunk's middle, sagging a little, and snapped.
        let points = vec![
            base,
            base + out * (radius + length * 0.5),
            base + out * (radius + length) + Vec3::NEG_Y * length * rng.range(0.0, 0.15),
        ];
        let radii = vec![thick, thick * 0.85, thick * 0.7];
        stems.push(Stem::new(
            1,
            Some((0, t)),
            points,
            radii,
            stems[0].v_start + total * t,
            true,
            radius * 0.5,
        ));
        made += 1;
    }
}

/// Fine twigs along the outer shoots, more of them toward each shoot's
/// end, turned out round it by the golden angle; half carry a finer twig
/// of their own. Long ones (a willow's whips) have more segments, so they
/// hang in a curve.
fn twigs(recipe: &TreeRecipe, growth: &Growth, stems: &mut Vec<Stem>, outer: f32, seed: u64) {
    let per_unit = growth.twigs.max(0.0);
    let length = growth.twig_length.max(0.0);
    if per_unit <= 0.0 || length <= 0.05 {
        return;
    }
    let thinnest = thinnest(recipe);
    let count = stems.len();
    let mut roll = 0.0f32;
    for index in 0..count {
        if stems[index].broken {
            continue;
        }
        let mut rng = Rng::new(seed ^ 0x7716_0000_0000_0000, index as u64);
        let total = stems[index].length();
        let gap = 1.0 / per_unit;
        let mut along = 0.0;
        let mut new: Vec<Stem> = Vec::new();
        while along < total {
            let stem = &stems[index];
            // Closer together toward the tip.
            let near_tip = (along / total.max(1e-6)).clamp(0.0, 1.0);
            along += gap * rng.range(0.6, 1.4) * (1.6 - near_tip);
            let t = (along / total.max(1e-6)).min(0.97);
            let (base, direction, radius) = stem.at(t);
            if radius > outer || along >= total {
                continue;
            }
            roll += 137.5f32.to_radians();
            let twig_length = length * rng.range(0.5, 1.3);
            let twig = twig(
                growth,
                &mut rng,
                (base, direction, radius),
                roll,
                twig_length,
                thinnest,
            );
            let twig = Stem::new(
                stem.level + 1,
                Some((index, t)),
                twig.0,
                twig.1,
                stem.v_start + total * t,
                false,
                radius * 0.9,
            );
            // A finer one off its middle, on about half of them.
            let finer = (rng.unit() < 0.5 && twig_length > 0.5).then(|| {
                let at = rng.range(0.35, 0.65);
                let from = twig.at(at);
                roll += 137.5f32.to_radians();
                let finer_length = twig_length * rng.range(0.35, 0.6);
                let (points, radii) =
                    self::twig(growth, &mut rng, from, roll, finer_length, thinnest);
                (at, points, radii, twig.v_start + twig.length() * at, from.2)
            });
            let level = twig.level;
            new.push(twig);
            if let Some((at, points, radii, v_start, radius)) = finer {
                // (its parent's place among the limbs, once these are added)
                let parent = count + new.len() - 1;
                new.push(Stem::new(
                    level + 1,
                    Some((parent, at)),
                    points,
                    radii,
                    v_start,
                    false,
                    radius * 0.9,
                ));
            }
        }
        // Each limb's twigs come after every grown limb, in order, so a
        // finer twig's parent is where it was counted.
        debug_assert!(new.iter().all(|twig| twig.parent.is_some()));
        let offset = stems.len() - count;
        for twig in &mut new {
            if let Some((parent, _)) = &mut twig.parent
                && *parent >= count
            {
                *parent += offset;
            }
        }
        stems.extend(new);
    }
}

/// One twig's points and radii, growing from `from` (a point on its limb,
/// the limb's direction and radius there), turned `roll` round it.
fn twig(
    growth: &Growth,
    rng: &mut Rng,
    from: (Vec3, Vec3, f32),
    roll: f32,
    length: f32,
    thinnest: f32,
) -> (Vec<Vec3>, Vec<f32>) {
    let (base, direction, radius) = from;
    let side = direction.any_orthonormal_vector();
    let axis = Quat::from_axis_angle(direction, roll + rng.range(-0.3, 0.3)) * side;
    let angle = rng.range(20.0f32, 48.0).to_radians();
    let mut heading = (Quat::from_axis_angle(axis, angle) * direction).normalize();
    // About a unit a segment: two for a short twig, more for a whip.
    let segments = (length.ceil() as usize).clamp(2, 7);
    let step = length / segments as f32;
    // Fine whatever it grows on: a twig is this year's wood.
    let start_radius = (radius * 0.6)
        .clamp(thinnest, thinnest * 1.6)
        .min(radius * 0.9);
    let mut point = base;
    let mut points = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for k in 0..=segments {
        points.push(point);
        let share = k as f32 / segments as f32;
        radii.push((start_radius * (1.0 - 0.55 * share)).max(thinnest * 0.5));
        let bent = (heading
            + Vec3::Y * growth.up * 0.35
            + Vec3::NEG_Y * growth.twig_droop.max(0.0) * 0.6
            + Vec3::new(
                rng.range(-0.4, 0.4),
                rng.range(-0.3, 0.3),
                rng.range(-0.4, 0.4),
            ))
        .normalize_or(heading);
        heading = turned_at_most(heading, bent, MAX_TURN.to_radians());
        point += heading * step;
    }
    (points, radii)
}
