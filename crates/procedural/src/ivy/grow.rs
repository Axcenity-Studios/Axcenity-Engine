//! How ivy grows: stems start from the foot of the surface and creep over
//! it a step at a time, drawn upwards, wandering, kept apart from each
//! other, branching now and then; round outer edges they turn onto the
//! next face, into inner corners they climb the face they meet, and where
//! nothing is in reach they hang free under their own weight.

use std::collections::HashMap;

use glam::Vec3;

use super::surface::{Hit, Surface};
use super::{IvyLook, IvyRecipe};
use crate::rng::Rng;

/// One growth step, in units (about 4 cm).
pub const STEP: f32 = 0.12;
/// How far off the surface a stem's middle line lies, under its radius.
pub const LIFT: f32 = 0.006;
/// The most nodes one plant may have, so a huge surface stays a size the
/// renderer can draw.
const MAX_NODES: usize = 60_000;

/// How many nodes each square unit of upright face may hold, so a whole
/// house is covered as densely as one wall, up to [`MOST_NODES`].
const NODES_PER_AREA: f32 = 160.0;
const MOST_NODES: usize = 400_000;
/// How close other stems may come before a stem turns away from them.
const PERSONAL_SPACE: f32 = 0.32;
/// The grid cell the stems' nodes are kept in, for keeping them apart.
const SPACE_CELL: f32 = 0.35;
/// The deepest branch of a branch of a branch.
const MAX_DEPTH: u32 = 4;

/// A point a stem grew through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Its middle line, `LIFT` off the surface (the stem's radius is added
    /// when it's meshed).
    pub position: Vec3,
    /// Which way the surface under it faces, or for a hanging stretch which
    /// way the surface it fell from faced.
    pub normal: Vec3,
    /// Which way the stem grows through it.
    pub direction: Vec3,
    /// Whether it clings to the surface (rather than hanging free).
    pub attached: bool,
}

/// One stem: its nodes, and the node of its parent stem it grows from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stem {
    pub nodes: Vec<Node>,
    /// The stem and node it branched from (`None` for one from the ground).
    pub parent: Option<(usize, usize)>,
    pub depth: u32,
    /// How many nodes grow beyond each node, this stem's and its
    /// branches' (the pipe model: a stem is as thick as what it feeds).
    pub carried: Vec<u32>,
}

/// Every stem of one plant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plant {
    pub stems: Vec<Stem>,
    /// How much thicker than a living plant's its stems are drawn (a dead
    /// plant's bare stems are what shows, so they read a little bolder).
    pub thickness: f32,
}

impl Plant {
    pub fn nodes(&self) -> usize {
        self.stems.iter().map(|s| s.nodes.len()).sum()
    }
}

/// A stem still growing.
struct Tip {
    stem: usize,
    position: Vec3,
    normal: Vec3,
    direction: Vec3,
    attached: bool,
    /// Steps left to grow.
    budget: u32,
    /// How far it has hung free since it last clung to something.
    hanging: f32,
    /// How strongly it is drawn upwards (side shoots barely are).
    climb: f32,
    /// Which way, and how hard, it leans sideways as it climbs: it drifts
    /// slowly, so stems wander across the wall and cross rather than climb
    /// in even columns.
    sway: f32,
    rng: Rng,
}

/// A grid cell of [`Space`].
type Cell = (i32, i32, i32);

/// The nodes grown so far, by grid cell, as (stem, node index, position).
#[derive(Default)]
struct Space {
    cells: HashMap<Cell, Vec<(u32, u32, Vec3)>>,
}

impl Space {
    fn cell(p: Vec3) -> (i32, i32, i32) {
        let c = (p / SPACE_CELL).floor();
        (c.x as i32, c.y as i32, c.z as i32)
    }

    fn add(&mut self, stem: usize, index: usize, p: Vec3) {
        self.cells
            .entry(Self::cell(p))
            .or_default()
            .push((stem as u32, index as u32, p));
    }

    /// Which way, and how hard, `p` is pushed away from other stems' nodes
    /// (and its own stem's from more than a few steps back), and how many
    /// are crowded right round it.
    fn push(&self, p: Vec3, stem: usize, index: usize) -> (Vec3, u32) {
        let c = Self::cell(p);
        let mut push = Vec3::ZERO;
        let mut crowd = 0;
        for x in c.0 - 1..=c.0 + 1 {
            for y in c.1 - 1..=c.1 + 1 {
                for z in c.2 - 1..=c.2 + 1 {
                    let Some(list) = self.cells.get(&(x, y, z)) else {
                        continue;
                    };
                    for &(s, i, q) in list {
                        if s as usize == stem && (index as i64 - i as i64).abs() < 8 {
                            continue;
                        }
                        let away = p - q;
                        let distance = away.length();
                        if distance < PERSONAL_SPACE && distance > 1e-5 {
                            push += away / distance * (1.0 - distance / PERSONAL_SPACE);
                            if distance < PERSONAL_SPACE * 0.4 {
                                crowd += 1;
                            }
                        }
                    }
                }
            }
        }
        (push, crowd)
    }
}

/// `v` with its part along `normal` taken out, one unit long (or `None`
/// when nothing is left).
fn along_surface(v: Vec3, normal: Vec3) -> Option<Vec3> {
    let flat = v - normal * v.dot(normal);
    (flat.length_squared() > 1e-8).then(|| flat.normalize())
}

/// A random unit vector.
fn random_unit(rng: &mut Rng) -> Vec3 {
    loop {
        let v = Vec3::new(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        );
        let l = v.length_squared();
        if l > 1e-3 && l <= 1.0 {
            return v / l.sqrt();
        }
    }
}

/// Where the ivy starts: spots along the foot of the surface's steep faces
/// (the bottom band, where a wall or a fence or a trunk meets the ground),
/// about `spacing` apart, at most `most`.
pub fn roots(surface: &Surface, seed: u32, spacing: f32, most: usize) -> Vec<Hit> {
    let (min, max) = surface.bounds();
    let band = (0.6_f32).min((max.y - min.y) * 0.5).max(0.05);
    // Each steep triangle's area, to pick spots on them fairly.
    let tris: Vec<([Vec3; 3], Vec3, f32)> = surface
        .triangles()
        .filter(|(_, n)| n.y.abs() < 0.6)
        .filter(|([a, b, c], _)| a.y.min(b.y).min(c.y) < min.y + band)
        .map(|(t, n)| {
            let area = 0.5 * (t[1] - t[0]).cross(t[2] - t[0]).length();
            (t, n, area)
        })
        .collect();
    let total: f32 = tris.iter().map(|t| t.2).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let mut found: Vec<Hit> = Vec::new();
    let mut rng = Rng::new(u64::from(seed), 0x1f1f);
    for _ in 0..20_000 {
        if found.len() >= most {
            break;
        }
        let mut pick = rng.unit() * total;
        let mut chosen = &tris[tris.len() - 1];
        for t in &tris {
            if pick < t.2 {
                chosen = t;
                break;
            }
            pick -= t.2;
        }
        let ([a, b, c], normal, _) = *chosen;
        let (mut u, mut v) = (rng.unit(), rng.unit());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let point = a + (b - a) * u + (c - a) * v;
        if point.y > min.y + band {
            continue;
        }
        if found.iter().any(|h| h.point.distance(point) < spacing) {
            continue;
        }
        found.push(Hit {
            point,
            normal,
            distance: 0.0,
        });
    }
    found
}

/// The settings a look grows by.
struct Habit {
    /// How strongly stems are drawn upwards.
    climb: f32,
    /// How much they wander.
    wander: f32,
    /// How likely each step is to start a branch, by depth.
    branching: [f32; 5],
    /// How hard a stem's slow sideways lean pulls it.
    drift: f32,
    /// How likely each step is to put out a short leafy side shoot, which
    /// grows across and down a few steps to fill the gaps between stems.
    shoots: f32,
}

fn habit(look: IvyLook) -> Habit {
    match look {
        IvyLook::EnglishIvy => Habit {
            climb: 0.42,
            wander: 0.6,
            drift: 0.7,
            branching: [0.12, 0.1, 0.08, 0.05, 0.0],
            shoots: 0.3,
        },
        // Dead ivy grew the same way; it only lost its leaves.
        IvyLook::DeadIvy => Habit {
            climb: 0.42,
            wander: 0.6,
            drift: 0.7,
            branching: [0.1, 0.08, 0.06, 0.04, 0.0],
            shoots: 0.12,
        },
    }
}

/// Grows the plant `recipe` describes over `surface`. A surface too big
/// for the node budget at the recipe's density is grown sparser, so the
/// plant still reaches as high, rather than every stem stopping at the
/// same height when the budget runs out.
pub fn grow(recipe: &IvyRecipe, surface: &Surface) -> Plant {
    if surface.is_empty() {
        return Plant::default();
    }
    let mut spacing = 1.2 / recipe.density.clamp(0.1, 4.0);
    // A post or a trunk is narrow: keep a few plants round its foot.
    while spacing > 0.3 && roots(surface, recipe.seed, spacing, 160).len() < 4 {
        spacing *= 0.6;
    }
    let mut tries = 0;
    loop {
        let (plant, ran_out) = grow_spaced(recipe, surface, spacing);
        tries += 1;
        if !ran_out || tries == 4 {
            return plant;
        }
        spacing *= 1.6;
    }
}

/// [`grow`] with roots `spacing` apart; true when the node budget ran out.
fn grow_spaced(recipe: &IvyRecipe, surface: &Surface, spacing: f32) -> (Plant, bool) {
    let mut plant = Plant::default();
    let habit = habit(recipe.look);
    plant.thickness = match recipe.look {
        IvyLook::EnglishIvy => 1.0,
        IvyLook::DeadIvy => 1.6,
    };
    let (min, max) = surface.bounds();
    let height = (max.y - min.y).max(1.0);
    let starts = roots(surface, recipe.seed, spacing, 160);
    // A main stem is long enough to climb the surface (and more when it's
    // older), turning and wandering as it goes.
    let length = recipe.amount.clamp(0.05, 1.0) * (height * 2.0 + 6.0);
    let hang_most = recipe.hang.clamp(0.0, 1.0) * 4.5;
    let mut space = Space::default();
    let mut tips: Vec<Tip> = Vec::new();
    for (i, root) in starts.iter().enumerate() {
        let mut rng = Rng::new(u64::from(recipe.seed), 1000 + i as u64);
        let up = along_surface(Vec3::Y, root.normal).unwrap_or(Vec3::X);
        let across = root.normal.cross(up).normalize_or(Vec3::X);
        // A plant puts up a few stems from its foot, fanned out.
        let fan = 2 + rng.below(3);
        let lean = rng.range(-0.5, 0.5);
        for k in 0..fan {
            let spread = if fan == 1 {
                0.0
            } else {
                k as f32 / (fan - 1) as f32 - 0.5
            };
            let angle = lean * 0.6 + spread * 1.9 + rng.range(-0.15, 0.15);
            let direction = (up * angle.cos() + across * angle.sin()).normalize();
            // The middle stems are the plant's leaders; the outer ones shorter.
            let reach = 1.0 - spread.abs() * 0.7;
            let budget = (length * reach * rng.range(0.6, 1.25) / STEP) as u32;
            plant.stems.push(Stem::default());
            tips.push(Tip {
                stem: plant.stems.len() - 1,
                position: root.point + root.normal * LIFT,
                normal: root.normal,
                direction,
                attached: true,
                budget,
                hanging: 0.0,
                climb: habit.climb,
                sway: lean + spread,
                rng: Rng::new(rng.next(), k as u64),
            });
        }
    }
    let ground = min.y;
    let mut total = 0;
    // Each round every stem still growing takes one step, so stems race
    // fairly and keep each other apart; branches join the next round.
    let steep: f32 = surface
        .triangles()
        .filter(|(_, n)| n.y.abs() < 0.6)
        .map(|(t, _)| 0.5 * (t[1] - t[0]).cross(t[2] - t[0]).length())
        .sum();
    let budget = ((steep * NODES_PER_AREA) as usize).clamp(MAX_NODES, MOST_NODES);
    while !tips.is_empty() && total < budget {
        let mut next = Vec::new();
        for mut tip in std::mem::take(&mut tips) {
            if total >= budget {
                break;
            }
            let stem = tip.stem;
            let index = plant.stems[stem].nodes.len();
            plant.stems[stem].nodes.push(Node {
                position: tip.position,
                normal: tip.normal,
                direction: tip.direction,
                attached: tip.attached,
            });
            space.add(stem, index, tip.position);
            total += 1;
            if tip.budget == 0 {
                continue;
            }
            tip.budget -= 1;
            let (push, crowd) = space.push(tip.position, stem, index);
            if crowd >= 3 && index > 4 {
                continue;
            }
            // Branch now and then (not right at a stem's start).
            let depth = plant.stems[stem].depth;
            if depth < MAX_DEPTH
                && index > 3
                && tip.attached
                && tip.rng.unit()
                    < habit.branching[depth as usize] * if index < 30 { 1.8 } else { 1.0 }
            {
                let side = tip.normal.cross(tip.direction).normalize_or_zero()
                    * if tip.rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let angle = tip.rng.range(0.6, 1.2);
                let direction = (tip.direction * angle.cos() + side * angle.sin()).normalize();
                let budget = (tip.budget as f32 * tip.rng.range(0.4, 0.85)) as u32;
                if budget > 6 {
                    plant.stems.push(Stem {
                        parent: Some((stem, index)),
                        depth: depth + 1,
                        ..Stem::default()
                    });
                    let child_seed = tip.rng.next();
                    next.push(Tip {
                        stem: plant.stems.len() - 1,
                        position: tip.position,
                        normal: tip.normal,
                        direction,
                        attached: true,
                        budget,
                        hanging: 0.0,
                        climb: habit.climb,
                        sway: tip.sway + tip.rng.range(-0.6, 0.6),
                        rng: Rng::new(child_seed, stem as u64),
                    });
                }
            } else if depth < MAX_DEPTH
                && index > 2
                && tip.attached
                && tip.rng.unit() < habit.shoots
            {
                // A short side shoot, across and down: it doesn't branch.
                let side = tip.normal.cross(tip.direction).normalize_or_zero()
                    * if tip.rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let down = along_surface(-Vec3::Y, tip.normal).unwrap_or(side);
                let direction = (side + down * tip.rng.range(0.0, 0.9)).normalize_or(side);
                let budget = tip.rng.range(3.0, 10.0) as u32;
                plant.stems.push(Stem {
                    parent: Some((stem, index)),
                    depth: MAX_DEPTH,
                    ..Stem::default()
                });
                let shoot_seed = tip.rng.next();
                next.push(Tip {
                    stem: plant.stems.len() - 1,
                    position: tip.position,
                    normal: tip.normal,
                    direction,
                    attached: true,
                    budget,
                    hanging: 0.0,
                    climb: 0.05,
                    sway: 0.0,
                    rng: Rng::new(shoot_seed, stem as u64 ^ 0x5300),
                });
            }
            let was_steep = tip.attached && tip.normal.y.abs() < 0.6;
            let face = tip.normal;
            if step(&mut tip, surface, &habit, push, hang_most, ground) {
                // Over a wall's top: shoots arch back out and hang down the
                // face it climbed, a fringe over the edge.
                if was_steep && tip.attached && tip.normal.y > 0.5 && hang_most > 0.0 {
                    let shoots = (hang_most * tip.rng.range(0.3, 0.75)) as u32;
                    for _ in 0..shoots {
                        plant.stems.push(Stem {
                            parent: Some((stem, index)),
                            depth: MAX_DEPTH,
                            ..Stem::default()
                        });
                        let across = face.cross(Vec3::Y) * tip.rng.range(-0.5, 0.5);
                        let fringe_seed = tip.rng.next();
                        next.push(Tip {
                            stem: plant.stems.len() - 1,
                            position: tip.position + face * 0.06,
                            normal: face,
                            direction: (face * 0.7 + across + Vec3::Y * 0.2).normalize(),
                            attached: false,
                            budget: (hang_most / STEP) as u32,
                            hanging: 0.0,
                            climb: 0.0,
                            sway: 0.0,
                            rng: Rng::new(fringe_seed, stem as u64 ^ 0xf00),
                        });
                    }
                }
                next.push(tip);
            }
        }
        tips = next;
    }
    // How thick each stretch is follows from what grows beyond it.
    carry(&mut plant);
    (plant, total >= budget)
}

/// Moves `tip` one step on; false when it stops growing.
fn step(
    tip: &mut Tip,
    surface: &Surface,
    habit: &Habit,
    push: Vec3,
    hang_most: f32,
    ground: f32,
) -> bool {
    let wander = random_unit(&mut tip.rng) * habit.wander;
    tip.sway = (tip.sway + tip.rng.range(-0.12, 0.12)).clamp(-0.9, 0.9);
    if tip.attached {
        let across = tip.normal.cross(Vec3::Y).normalize_or_zero();
        let mut want = tip.direction
            + Vec3::Y * tip.climb
            + across * (tip.sway * habit.drift)
            + wander
            + push * 0.6;
        // Stems on a ceiling or a sill have no up to climb: they wander.
        want = along_surface(want, tip.normal).unwrap_or(tip.direction);
        let candidate = tip.position + want * STEP;
        // Into an inner corner: climb the face it meets.
        if let Some(hit) = surface.ray(tip.position, want, STEP * 1.2)
            && hit.normal.dot(tip.normal) < 0.9
        {
            tip.normal = hit.normal;
            tip.position = hit.point + hit.normal * LIFT;
            tip.direction = along_surface(want, hit.normal).unwrap_or(want);
            return true;
        }
        // On along this face, kept to it.
        if let Some(hit) = surface.nearest(candidate, STEP * 0.6, tip.normal)
            && hit.normal.dot(tip.normal) > 0.5
        {
            tip.normal = hit.normal;
            tip.position = hit.point + hit.normal * LIFT;
            tip.direction = along_surface(want, hit.normal).unwrap_or(want);
            return tip.position.y > ground - 0.05;
        }
        // Over an outer edge: round onto the next face.
        let round = candidate - tip.normal * STEP * 0.9;
        if let Some(hit) = surface.nearest(round, STEP * 1.1, -tip.normal * 0.5 + want)
            && hit.normal.dot(tip.normal) < 0.95
        {
            let before = tip.position;
            tip.normal = hit.normal;
            tip.position = hit.point + hit.normal * LIFT;
            tip.direction = along_surface(tip.position - before, hit.normal).unwrap_or(want);
            return tip.position.y > ground - 0.05;
        }
        // Nothing to hold on to: it hangs out over the edge.
        tip.attached = false;
        tip.direction = (want + tip.normal * 0.4 - Vec3::Y * 0.6).normalize();
        tip.position += tip.direction * STEP;
        return hang_most > 0.0;
    }
    // Hanging: its own weight bends it down, it sways a little out.
    tip.hanging += STEP;
    if tip.hanging > hang_most * tip.rng.range(0.4, 1.0) {
        return false;
    }
    let want = (tip.direction * 0.55 - Vec3::Y * 0.9 + wander * 0.35).normalize();
    if let Some(hit) = surface.ray(tip.position, want, STEP * 1.2) {
        // It falls onto something (a sill, a wall below): it clings again.
        tip.attached = true;
        tip.hanging = 0.0;
        tip.normal = hit.normal;
        tip.position = hit.point + hit.normal * LIFT;
        tip.direction = along_surface(want, hit.normal).unwrap_or(want);
        return true;
    }
    tip.direction = want;
    tip.position += want * STEP;
    tip.position.y > ground + 0.05
}

/// Fills each stem's `carried`: the nodes after each node, its branches'
/// with theirs.
fn carry(plant: &mut Plant) {
    for stem in &mut plant.stems {
        stem.carried = vec![0; stem.nodes.len()];
    }
    // Branches come after the stems they grow from, so from the last stem
    // back every branch is counted before its parent.
    for s in (0..plant.stems.len()).rev() {
        let n = plant.stems[s].nodes.len();
        let mut running = 0u32;
        for i in (0..n).rev() {
            running += 1 + plant.stems[s].carried[i];
            plant.stems[s].carried[i] = running;
        }
        if let (Some((p, at)), Some(&first)) =
            (plant.stems[s].parent, plant.stems[s].carried.first())
            && let Some(slot) = plant.stems[p].carried.get_mut(at)
        {
            *slot += first;
        }
    }
}
