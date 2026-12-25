//! Fences and gates round a house's plot (building gap list item 9): a
//! **PlanFence** from `Start` to `End` on the plan, and [`fence_along`],
//! a fence along any path on any ground, which the roads' roadside fences
//! use too.
//!
//! Every style is built at a real fence's sizes ([`Style`]): posts set at
//! most a bay apart (8 ft for wood, 6 ft for metal, 10 ft for split
//! rails), rails between them and the infill (pickets, boards, rails or
//! metal pickets) on the rails. On a slope a fence either follows the
//! ground (`Follow`: racked, its rails parallel to the ground between
//! posts) or steps down it in level bays (`Step`), and its posts stand in
//! the ground under them, whatever the ground does.
//!
//! A gate ([`Gate`]) is cut into a run: a walk gate (one 40 inch leaf) or
//! a drive gate (two leaves, 12 ft across), hung between heavier gate
//! posts on two strap hinges, with a latch. Its leaves are built as the
//! style's fence is (a braced frame behind the pickets or boards, a five
//! bar frame for rail fences, a welded frame for metal) and hang level
//! a little above the ground under them.
//!
//! Pieces that repeat (pickets, boards, split rails, posts) share one
//! model each, in a few tones, so a long fence costs a few models.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

mod chain_link;

pub(crate) use chain_link::picture as chain_link_picture;

use super::openings::across_grain;
use super::railings::beam;
use super::*;
use crate::building::{Cutout, Swept};

/// Units in a millimetre (1 unit is 0.35 m).
const MM: f32 = 1.0 / 350.0;
/// Units a texture repeats over on a fence's own solids.
const TILE: f32 = 8.0;
/// How far a post reaches down into the ground, so bumps between
/// samples never show its foot.
const BURY: f32 = 150.0 * MM;
/// Units between the ground and the foot of pickets and boards.
const CLEAR: f32 = 50.0 * MM;
/// Units between a gate leaf and its posts, on each side.
const SWING_GAP: f32 = 12.0 * MM;
/// How many tones of each repeated piece a fence has.
const TONES: u32 = 5;
/// The steps a stepped bay's boards are lengthened in, down to the
/// ground under them.
const REACH: f32 = 25.0 * MM;
/// How far a chain link fence's top rail's middle is under its height.
const RAIL_DROP: f32 = 18.0 * MM;

/// How a fence is built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    /// A front yard's: pointed 1x4 pickets 2 1/2 inches apart on two
    /// rails, 3 1/2 ft tall, posts with flat caps.
    #[default]
    Picket,
    /// A back yard's: dog-eared 1x6 boards tight together on three rails
    /// on edge, 6 ft tall, the posts behind the boards.
    Privacy,
    /// A paddock's post-and-rail: three 1x6 boards on the posts' faces,
    /// 4 ft tall.
    Ranch,
    /// Rough split rails, 10 ft long, through split posts: two rails, or
    /// three on a fence 3 ft tall or more.
    SplitRail,
    /// Ornamental aluminium: square pickets with spear tops through three
    /// rails, square posts with caps, black, 4 ft tall.
    Metal,
    /// Galvanized chain link: 2 inch woven wire diamonds on round pipe
    /// posts at most 10 ft apart, under a pipe top rail, a tension wire
    /// along the foot, 4 ft tall.
    ChainLink,
}

impl Style {
    pub const ALL: [Style; 6] = [
        Style::Picket,
        Style::Privacy,
        Style::Ranch,
        Style::SplitRail,
        Style::Metal,
        Style::ChainLink,
    ];

    /// The style a property names (`PlanFenceStyle`), Picket if none.
    pub fn of(value: Option<&Value>) -> Style {
        let Some(Value::EnumItem(item)) = value else {
            return Style::Picket;
        };
        Style::ALL
            .into_iter()
            .find(|style| style.name() == item.item)
            .unwrap_or_default()
    }

    /// Its name, as the enum's item.
    pub fn name(self) -> &'static str {
        match self {
            Style::Picket => "Picket",
            Style::Privacy => "Privacy",
            Style::Ranch => "Ranch",
            Style::SplitRail => "SplitRail",
            Style::Metal => "Metal",
            Style::ChainLink => "ChainLink",
        }
    }

    /// Its usual height, in units.
    pub fn height(self) -> f32 {
        MM * match self {
            Style::Picket | Style::SplitRail => 1067.0,
            Style::Privacy => 1829.0,
            Style::Ranch | Style::Metal | Style::ChainLink => 1219.0,
        }
    }

    /// The most units between its posts' middles.
    pub fn bay(self) -> f32 {
        MM * match self {
            Style::Picket | Style::Privacy | Style::Ranch => 2438.0,
            Style::SplitRail | Style::ChainLink => 3048.0,
            Style::Metal => 1829.0,
        }
    }

    /// Its usual material and colour: white paint, cedar, weathered
    /// wood, black metal or galvanized steel.
    pub fn finish(self) -> (Material, Color3) {
        match self {
            Style::Picket | Style::Ranch => (Material::Wood, Color3::new(0.93, 0.92, 0.88)),
            Style::Privacy => (Material::Wood, Color3::new(0.66, 0.47, 0.32)),
            Style::SplitRail => (Material::Wood, Color3::new(0.6, 0.56, 0.5)),
            Style::Metal => (Material::Metal, Color3::new(0.06, 0.06, 0.065)),
            Style::ChainLink => (Material::Metal, Color3::new(0.66, 0.67, 0.66)),
        }
    }

    /// Half across one of its line posts.
    fn post_half(self) -> f32 {
        MM * match self {
            Style::Picket | Style::Privacy | Style::Ranch => 44.5,
            Style::SplitRail => 80.0,
            Style::Metal => 25.5,
            // 1 7/8 inch pipe.
            Style::ChainLink => 24.0,
        }
    }

    /// Half across one of its gate posts.
    fn gate_post_half(self) -> f32 {
        MM * match self {
            Style::Picket | Style::Privacy | Style::Ranch => 70.0,
            Style::SplitRail => 90.0,
            Style::Metal => 38.0,
            // 2 3/8 inch pipe.
            Style::ChainLink => 30.0,
        }
    }
}

/// How a fence meets a slope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Slope {
    /// Racked: its rails and the tops of its pickets run parallel to the
    /// ground from post to post.
    #[default]
    Follow,
    /// Stepped: each bay level, standing on the higher ground at its
    /// ends, so it steps down the slope.
    Step,
}

impl Slope {
    /// The way a property (`PlanFenceSlope`) names, Follow if none.
    pub fn of(value: Option<&Value>) -> Slope {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Step" => Slope::Step,
            _ => Slope::Follow,
        }
    }
}

/// A gate in a fence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Gate {
    #[default]
    None,
    /// One leaf 40 inches wide: a garden or side gate.
    Walk,
    /// Two leaves meeting in the middle, 12 ft across: a drive gate.
    Drive,
}

impl Gate {
    /// The gate a property (`PlanFenceGate`) names, none if none.
    pub fn of(value: Option<&Value>) -> Gate {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Walk" => Gate::Walk,
            Some(Value::EnumItem(item)) if item.item == "Drive" => Gate::Drive,
            _ => Gate::None,
        }
    }

    /// Units clear between its posts' faces.
    pub fn width(self) -> f32 {
        MM * match self {
            Gate::None => 0.0,
            Gate::Walk => 1016.0,
            Gate::Drive => 3658.0,
        }
    }
}

/// How a fence made by [`fence_along`] looks: a PlanFence's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct FenceLook {
    pub style: Style,
    /// Units from the ground to the top of its pickets, boards or top
    /// rail.
    pub height: f32,
    pub slope: Slope,
    pub material: Material,
    pub color: Color3,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    /// Its good side (pickets, boards, a ranch fence's boards) faces the
    /// left of its path, seen from above going along it, instead of the
    /// right (`Vec2::perp` of the way it goes: +Z going along +X). The
    /// rails, braces and hinges are on the other side.
    pub flip: bool,
}

impl FenceLook {
    /// A fence of `style` at its usual height and finish.
    pub fn new(style: Style) -> FenceLook {
        let (material, color) = style.finish();
        FenceLook {
            style,
            height: style.height(),
            slope: Slope::Follow,
            material,
            color,
            variant: None,
            flip: false,
        }
    }

    /// The material and colour its pieces are drawn in: its own, except
    /// that a Metal or ChainLink fence is metal (in its own colour if its
    /// material is Metal, else black or galvanized), and Picket and Ranch fences of plain Wood are
    /// painted: smooth paint in their colour, as the plan's trim is, with
    /// no grain showing through (a material file keeps its grain).
    fn finish(&self) -> (Material, Color3, Option<String>) {
        match self.style {
            Style::Metal | Style::ChainLink if self.material != Material::Metal => {
                let (material, color) = self.style.finish();
                (material, color, None)
            }
            Style::Picket | Style::Ranch
                if self.material == Material::Wood && self.variant.is_none() =>
            {
                (Material::Plastic, self.color, None)
            }
            _ => (self.material, self.color, self.variant.clone()),
        }
    }
}

/// A stretch of a fence's path left open, as units along it: a gap
/// (`gate` None) or a gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub from: f32,
    pub to: f32,
    pub gate: Gate,
}

impl Opening {
    /// A gate whose middle is `at` units along a path.
    pub fn gate(at: f32, gate: Gate, style: Style) -> Opening {
        let half = gate.width() / 2.0 + style.gate_post_half() + SWING_GAP;
        Opening {
            from: at - half,
            to: at + half,
            gate,
        }
    }
}

/// One PlanFence, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Fence {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    pub style: Style,
    pub height: f32,
    pub slope: Slope,
    pub gate: Gate,
    /// Where the gate's middle is, from its Start (0) to its End (1).
    pub gate_at: f32,
    pub material: Material,
    pub variant: Option<String>,
    pub color: Color3,
}

impl Fence {
    /// Its look, for [`fence_along`].
    pub fn look(&self) -> FenceLook {
        FenceLook {
            style: self.style,
            height: self.height,
            slope: self.slope,
            material: self.material,
            color: self.color,
            variant: self.variant.clone(),
            flip: false,
        }
    }

    /// Its gate, as an opening along it, if it has one and is long enough.
    pub fn opening(&self) -> Option<Opening> {
        if self.gate == Gate::None {
            return None;
        }
        let length = self.start.distance(self.end);
        let opening = Opening::gate(0.0, self.gate, self.style);
        let half = (opening.to - opening.from) / 2.0;
        // Room for the gate and its posts, short of its ends' posts.
        let room = half + self.style.post_half() * 2.0;
        (length >= room * 2.0).then(|| {
            let at = (self.gate_at.clamp(0.0, 1.0) * length).clamp(room, length - room);
            Opening::gate(at, self.gate, self.style)
        })
    }
}

/// What `fence` makes, on the plan: posts standing on the ground under
/// them (`plan.ground_at`), at its `Start` and its `End` (unless another
/// of `plan`'s fences starts there) and evenly between, its rails and
/// infill, and its gate.
pub fn fence_blocks(plan: &Plan, fence: &Fence) -> Vec<Block> {
    if fence.start.distance(fence.end) < 0.1 {
        return Vec::new();
    }
    let shared = plan
        .fences
        .iter()
        .any(|other| other.id != fence.id && other.start.distance(fence.end) <= JOIN);
    let openings: Vec<Opening> = fence.opening().into_iter().collect();
    // Its good side faces out, away from the middle of the plan's walls
    // (or the plan's own middle).
    let ends: Vec<Vec2> = plan.walls.iter().flat_map(|w| [w.start, w.end]).collect();
    let middle = if ends.is_empty() {
        Vec2::ZERO
    } else {
        ends.iter().sum::<Vec2>() / ends.len() as f32
    };
    let right = (fence.end - fence.start).perp();
    let look = FenceLook {
        flip: right.dot(middle - (fence.start + fence.end) / 2.0) > 0.0,
        ..fence.look()
    };
    build(
        &[fence.start, fence.end],
        &|p| plan.ground_at(p),
        &look,
        &openings,
        !shared,
    )
}

/// A fence along `path` (points on the plan or in the world, X and Z),
/// standing on `ground` (the ground's height under a point), as `look`
/// says, with `openings` (units along the path) left open or gated: a
/// post at each end, at each turn and evenly between, at most its style's
/// bay apart.
pub fn fence_along(
    path: &[Vec2],
    ground: &dyn Fn(Vec2) -> f32,
    look: &FenceLook,
    openings: &[Opening],
) -> Vec<Block> {
    build(path, ground, look, openings, true)
}

/// A gate on its own between `hinge` and `latch` (the middles of its two
/// posts), standing on `ground`, as `look` says: its posts and one leaf,
/// or two meeting in the middle if `double`.
pub fn gate_between(
    hinge: Vec2,
    latch: Vec2,
    ground: &dyn Fn(Vec2) -> f32,
    look: &FenceLook,
    double: bool,
) -> Vec<Block> {
    let mut out = Vec::new();
    let mut fence = Builder::new(&mut out, ground, look);
    for at in [hinge, latch] {
        fence.post(at, ground(at), None, true, latch - hinge);
    }
    fence.gate(hinge, latch, double);
    out
}

/// The units along `path` at each of its points.
fn distances(path: &[Vec2]) -> Vec<f32> {
    let mut along = vec![0.0];
    for w in path.windows(2) {
        along.push(along.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    along
}

/// The point `s` units along `path` (`along` its distances).
fn point_at(path: &[Vec2], along: &[f32], s: f32) -> Vec2 {
    for i in 0..path.len().saturating_sub(1) {
        if s <= along[i + 1] || i + 2 == path.len() {
            let length = (along[i + 1] - along[i]).max(1e-6);
            return path[i].lerp(path[i + 1], ((s - along[i]) / length).clamp(0.0, 1.0));
        }
    }
    path.first().copied().unwrap_or(Vec2::ZERO)
}

fn build(
    path: &[Vec2],
    ground: &dyn Fn(Vec2) -> f32,
    look: &FenceLook,
    openings: &[Opening],
    end_post: bool,
) -> Vec<Block> {
    let mut out = Vec::new();
    if path.len() < 2 {
        return out;
    }
    let along = distances(path);
    let total = along.last().copied().unwrap_or(0.0);
    if total < 0.1 {
        return out;
    }
    // The runs between openings, and the openings between them.
    let mut cuts: Vec<Opening> = openings
        .iter()
        .map(|o| Opening {
            from: o.from.min(o.to).max(0.0),
            to: o.to.max(o.from).min(total),
            gate: o.gate,
        })
        .filter(|o| o.to - o.from > 0.05)
        .collect();
    cuts.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut runs: Vec<(f32, f32)> = Vec::new();
    let mut gaps: Vec<Opening> = Vec::new();
    let mut from = 0.0;
    for cut in cuts {
        if cut.from < from {
            continue;
        }
        runs.push((from, cut.from));
        gaps.push(cut);
        from = cut.to;
    }
    runs.push((from, total));
    let mut fence = Builder::new(&mut out, ground, look);
    let bay = look.style.bay();
    let runs_count = runs.len();
    for (r, &(a, b)) in runs.iter().enumerate() {
        // Its points: its ends and the path's turns between them.
        let mut points = vec![point_at(path, &along, a)];
        for (i, &s) in along.iter().enumerate() {
            if s > a + 1e-3 && s < b - 1e-3 {
                points.push(path[i]);
            }
        }
        points.push(point_at(path, &along, b));
        // Posts: at each point, and evenly between them a bay apart.
        let mut posts = vec![points[0]];
        for w in points.windows(2) {
            let bays = (w[0].distance(w[1]) / bay).ceil().max(1.0) as usize;
            for k in 1..=bays {
                posts.push(w[0].lerp(w[1], k as f32 / bays as f32));
            }
        }
        posts.dedup_by(|p, q| p.distance(*q) < 0.02);
        let gated_before = r > 0 && gaps[r - 1].gate != Gate::None;
        let gated_after = r < gaps.len() && gaps[r].gate != Gate::None;
        fence.run(
            &posts,
            (gated_before, gated_after),
            end_post || r + 1 < runs_count,
        );
    }
    // The gates, between the posts either side of them.
    for gap in gaps.iter().filter(|g| g.gate != Gate::None) {
        let hinge = point_at(path, &along, gap.from);
        let latch = point_at(path, &along, gap.to);
        fence.gate(hinge, latch, gap.gate == Gate::Drive);
    }
    out
}

/// What makes a fence's pieces.
struct Builder<'a> {
    out: &'a mut Vec<Block>,
    ground: &'a dyn Fn(Vec2) -> f32,
    style: Style,
    height: f32,
    slope: Slope,
    material: Material,
    color: Color3,
    variant: Option<String>,
    /// Which way its good side faces from the path: 1 its right
    /// (`perp`), -1 its left.
    side: f32,
    /// Shared solids, by what they are and their size in millimetres.
    shared: HashMap<(&'static str, i32, u32), Arc<Swept>>,
}

impl<'a> Builder<'a> {
    fn new(out: &'a mut Vec<Block>, ground: &'a dyn Fn(Vec2) -> f32, look: &FenceLook) -> Self {
        let (material, color, variant) = look.finish();
        Builder {
            out,
            ground,
            style: look.style,
            height: look.height.clamp(0.5, 20.0),
            slope: look.slope,
            material,
            color,
            variant,
            side: if look.flip { -1.0 } else { 1.0 },
            shared: HashMap::new(),
        }
    }

    /// Whether its pieces show bare or stained wood, so vary more.
    fn grain(&self) -> bool {
        matches!(self.material, Material::Wood | Material::WoodPlanks) && self.variant.is_none()
    }

    /// A plain part's look in tone `k`, its grain up.
    fn part(&self, k: u32) -> Look {
        Look::Part {
            wedge: false,
            material: self.material,
            color: shade(self.color, k, self.grain()),
            transparency: 0.0,
            place: None,
            variant: self.variant.clone(),
        }
    }

    /// A plain part lying along a rail, its grain along it.
    fn lying(&self, k: u32) -> Look {
        across_grain(&self.part(k))
    }

    /// Metal fittings: hinges and latches.
    fn iron() -> Look {
        Look::Part {
            wedge: false,
            material: Material::Metal,
            color: Color3::new(0.08, 0.08, 0.08),
            transparency: 0.0,
            place: None,
            variant: None,
        }
    }

    /// The solid `make` builds, shared between every piece of this fence
    /// with the same `kind`, `size` (mm) and tone `k`.
    fn solid(
        &mut self,
        kind: &'static str,
        size: f32,
        k: u32,
        make: impl FnOnce() -> Body,
    ) -> Arc<Swept> {
        let key = (kind, (size / MM).round() as i32, k);
        if let Some(found) = self.shared.get(&key) {
            return found.clone();
        }
        let swept = Arc::new(Swept {
            body: make(),
            path: vec![Vec3::ZERO, Vec3::Y],
            closed: false,
            material: self.material,
            color: shade(self.color, k, self.grain()),
            variant: self.variant.clone(),
            transparency: 0.0,
            cutout: None,
        });
        self.shared.insert(key, swept.clone());
        swept
    }

    /// Units from the ground to a post's top, for this style.
    fn post_top(&self, gate: bool) -> f32 {
        let h = self.height;
        let above = MM
            * match self.style {
                Style::Picket => 75.0,
                Style::Privacy => -25.0,
                Style::Ranch => 50.0,
                Style::SplitRail => 0.0,
                Style::Metal => 25.0,
                // A cap over the top rail.
                Style::ChainLink => 20.0,
            };
        h + above + if gate { 50.0 * MM } else { 0.0 }
    }

    /// The bay from `a` to `b`: where its infill stands at each end
    /// (the ground under it, or its step's level).
    fn bases(&self, a: Vec2, b: Vec2) -> (f32, f32) {
        let (ga, gb) = ((self.ground)(a), (self.ground)(b));
        match self.slope {
            Slope::Follow => (ga, gb),
            Slope::Step => {
                let level = ga.max(gb).max((self.ground)((a + b) / 2.0));
                (level, level)
            }
        }
    }

    /// A run of fence through `posts` (on the ground), `gated` at its
    /// start and end (heavier posts there), its last post left out unless
    /// `last`.
    fn run(&mut self, posts: &[Vec2], gated: (bool, bool), last: bool) {
        if posts.len() < 2 {
            return;
        }
        let bays: Vec<(f32, f32)> = posts.windows(2).map(|w| self.bases(w[0], w[1])).collect();
        for (i, &at) in posts.iter().enumerate() {
            let gate = (i == 0 && gated.0) || (i + 1 == posts.len() && gated.1);
            if i + 1 == posts.len() && !last && !gate {
                continue;
            }
            // Tall enough for the higher bay it holds (a step's).
            let level = [
                i.checked_sub(1).map(|b| bays[b].1),
                bays.get(i).map(|b| b.0),
            ]
            .into_iter()
            .flatten()
            .fold(f32::MIN, f32::max);
            let along = if i + 1 < posts.len() {
                posts[i + 1] - at
            } else {
                at - posts[i - 1]
            };
            self.post(at, (self.ground)(at), Some(level), gate, along);
        }
        for (w, &bases) in posts.windows(2).zip(&bays) {
            self.bay(w[0], w[1], bases);
        }
    }

    /// A post at `at` on `ground`, tall enough for infill standing on
    /// `level` (the ground if none), facing `along` the fence.
    fn post(&mut self, at: Vec2, ground: f32, level: Option<f32>, gate: bool, along: Vec2) {
        let d = along.try_normalize().unwrap_or(Vec2::X);
        let half = if gate {
            self.style.gate_post_half()
        } else {
            self.style.post_half()
        };
        let foot = ground - BURY;
        let top = level.unwrap_or(ground).max(ground) + self.post_top(gate);
        let length = top - foot;
        let k = tone_index(at, 7);
        let name = if gate { "GatePost" } else { "FencePost" };
        let (rough, metal) = (self.style == Style::SplitRail, self.style == Style::Metal);
        if self.style == Style::ChainLink {
            // A round pipe: a gate or end post's dome cap, a line post's
            // loop cap that the top rail runs through.
            let cap = half + 4.0 * MM;
            let section = [
                (half, 0.0),
                (half, length - 45.0 * MM),
                (cap, length - 45.0 * MM),
                (cap, length - 12.0 * MM),
                (cap * if gate { 0.55 } else { 0.85 }, length),
            ];
            let swept = self.solid(name, length * 1000.0 + half, k, || {
                chain_link::round_stack(&section)
            });
            self.out.push(solid_block(
                name,
                &swept,
                Vec3::new(at.x, foot, at.y),
                turn(d),
            ));
            return;
        }
        let section = if rough {
            // A split post: wider along the fence, where its rails go
            // through, with a sloped top shedding the rain.
            vec![
                (half, half * 0.8, 0.0),
                (half, half * 0.8, length - 40.0 * MM),
                (half * 0.7, half * 0.6, length),
            ]
        } else if metal {
            let cap = half + 6.0 * MM;
            vec![
                (half, half, 0.0),
                (half, half, length - 10.0 * MM),
                (cap, cap, length - 10.0 * MM),
                (cap, cap, length - 4.0 * MM),
                (cap * 0.5, cap * 0.5, length),
            ]
        } else if !gate && matches!(self.style, Style::Privacy | Style::Ranch) {
            // Plain, behind boards or carrying them.
            vec![(half, half, 0.0), (half, half, length)]
        } else {
            // A flat cap board overhanging it, eased to a low point.
            let cap = half + 19.0 * MM;
            vec![
                (half, half, 0.0),
                (half, half, length - 25.0 * MM),
                (cap, cap, length - 25.0 * MM),
                (cap, cap, length - 10.0 * MM),
                (half * 0.8, half * 0.8, length),
            ]
        };
        let swept = self.solid(name, length * 1000.0 + half, k, || square_stack(&section));
        self.out.push(solid_block(
            name,
            &swept,
            Vec3::new(at.x, foot, at.y),
            turn(d),
        ));
    }

    /// The infill and rails of the bay between the posts at `a` and `b`,
    /// standing on `bases` (on the ground at each end, or a step's level).
    fn bay(&mut self, a: Vec2, b: Vec2, bases: (f32, f32)) {
        let Some(d) = (b - a).try_normalize() else {
            return;
        };
        let n = d.perp() * self.side;
        let length = a.distance(b);
        let h = self.height;
        let post = self.style.post_half();
        // A point `s` along the bay (from `a`'s middle), `z` across (to
        // the front, +n) and `y` above the bay's base there.
        let at = |s: f32, y: f32, z: f32| {
            let t = (s / length).clamp(0.0, 1.0);
            let p = a + d * s + n * z;
            Vec3::new(p.x, bases.0 + (bases.1 - bases.0) * t + y, p.y)
        };
        let pitch = ((bases.1 - bases.0) / length).atan();
        let k = tone_index(a, 3);
        match self.style {
            Style::Picket | Style::Privacy => {
                let privacy = self.style == Style::Privacy;
                // Rails between the posts, their front flush with the
                // posts' fronts: 2x3s flat for pickets, 2x4s on edge for
                // boards.
                let (rail, heights): ((f32, f32), Vec<f32>) = if privacy {
                    (
                        (38.0 * MM, 89.0 * MM),
                        vec![250.0 * MM, h / 2.0, h - 250.0 * MM],
                    )
                } else {
                    ((38.0 * MM, 64.0 * MM), vec![230.0 * MM, h - 230.0 * MM])
                };
                let z = post - rail.0 / 2.0;
                for (i, &y) in heights.iter().enumerate() {
                    let look = self.lying(k + i as u32);
                    self.out.extend(beam(
                        "FenceRail",
                        at(post, y, z),
                        at(length - post, y, z),
                        rail,
                        &look,
                    ));
                }
                // Pickets between the posts' faces 2 1/2 inches apart, or
                // boards across the posts 1/4 inch apart.
                let (width, thick, gap) = if privacy {
                    (140.0 * MM, 16.0 * MM, 6.0 * MM)
                } else {
                    (89.0 * MM, 19.0 * MM, 64.0 * MM)
                };
                let (from, room) = if privacy {
                    (0.0, length)
                } else {
                    (post, length - post * 2.0)
                };
                let count = if privacy {
                    (room / (width + gap)).round().max(1.0) as usize
                } else {
                    ((room - gap) / (width + gap)).floor().max(1.0) as usize
                };
                let step = room / count as f32;
                let name = if privacy { "FenceBoard" } else { "Picket" };
                let z = post + thick / 2.0;
                let stepped = self.slope == Slope::Step;
                for i in 0..count {
                    let s = from + step * (i as f32 + 0.5);
                    let p = a + d * s;
                    let k = tone_index(p, i as u32);
                    // A level bay's boards reach down to the ground falling
                    // away under them, in lengths of `REACH`, so a step
                    // leaves no open wedge below it.
                    let below = if stepped {
                        let base = bases.0 + (bases.1 - bases.0) * (s / length).clamp(0.0, 1.0);
                        ((base - (self.ground)(p)).max(0.0) / REACH).floor() * REACH
                    } else {
                        0.0
                    };
                    let tall = h - CLEAR + below;
                    let swept = self.solid(name, tall, k, || {
                        extrude(&board_outline(width, tall, !privacy), thick)
                    });
                    // Upright, as real pickets stand on a slope.
                    self.out
                        .push(solid_block(name, &swept, at(s, CLEAR - below, z), turn(d)));
                }
            }
            Style::Ranch => {
                // Three 1x6 boards on the posts' fronts, end to end.
                let (board, thick) = (140.0 * MM, 19.0 * MM);
                let low = (330.0 * MM).min(h * 0.3);
                let z = post + thick / 2.0;
                for i in 0..3 {
                    let top = low + board + (h - low - board) * i as f32 / 2.0;
                    let y = top - board / 2.0;
                    let look = self.lying(k + i);
                    self.out.extend(beam(
                        "FenceBoard",
                        at(0.0, y, z),
                        at(length, y, z),
                        (thick, board),
                        &look,
                    ));
                }
            }
            Style::SplitRail => {
                // Rough rails through the posts, a little past them.
                let count = if h >= 900.0 * MM { 3 } else { 2 };
                let low = (300.0 * MM).min(h * 0.3);
                let high = h - 200.0 * MM;
                let reach = post * 0.6;
                let long = length + reach * 2.0;
                let rotation =
                    turn(d) * Quat::from_rotation_z(pitch) * Quat::from_rotation_y(FRAC_PI_2);
                for i in 0..count {
                    let y = low + (high - low) * i as f32 / (count - 1) as f32;
                    let k = (tone_index(a, 11 + i as u32) + i as u32) % TONES;
                    let swept =
                        self.solid("SplitRail", long, k, || extrude(&split_section(k), long));
                    let middle = at(length / 2.0, y, 0.0);
                    self.out.push(Block {
                        name: "FenceRail",
                        center: middle,
                        rotation,
                        size: size_of(&swept.body),
                        look: Look::Swept(swept),
                    });
                }
            }
            Style::Metal => {
                // Three rails, the top two a band under the spears.
                let rail = (25.0 * MM, 32.0 * MM);
                let heights = [110.0 * MM, h - 210.0 * MM, h - 110.0 * MM];
                let look = self.part(0);
                for y in heights {
                    self.out.extend(beam(
                        "FenceRail",
                        at(post, y, 0.0),
                        at(length - post, y, 0.0),
                        rail,
                        &look,
                    ));
                }
                // 5/8 inch pickets 4 1/2 inches apart, through the rails.
                self.metal_pickets(a, d, length, post, bases, 70.0 * MM, h);
            }
            Style::ChainLink => {
                // A 1 3/8 inch top rail through the posts' caps, the fabric
                // on the posts' outside faces from it down to a tension
                // wire near the ground.
                let rail = h - RAIL_DROP;
                let rotation =
                    turn(d) * Quat::from_rotation_z(pitch) * Quat::from_rotation_y(FRAC_PI_2);
                for (radius, y, z, k) in [
                    (17.5 * MM, rail, 0.0, 0),
                    (2.5 * MM, CLEAR + 40.0 * MM, post + 4.0 * MM, 1),
                ] {
                    let long = length.hypot(bases.1 - bases.0);
                    let swept = self.solid("FencePipe", long + radius, k, || {
                        chain_link::pipe(radius, long)
                    });
                    self.out.push(Block {
                        name: "FenceRail",
                        center: at(length / 2.0, y, z),
                        rotation,
                        size: size_of(&swept.body),
                        look: Look::Swept(swept),
                    });
                }
                let fabric = self.fabric(length, CLEAR, rail, bases.1 - bases.0);
                self.out.push(Block {
                    name: "ChainLink",
                    center: {
                        let size = size_of(&fabric.body);
                        let low = CLEAR + (bases.1 - bases.0).min(0.0);
                        at(length / 2.0, 0.0, post + 4.0 * MM) - Vec3::Y * (bases.1 - bases.0) / 2.0
                            + Vec3::Y * (low + size.y / 2.0)
                    },
                    rotation: turn(d),
                    size: size_of(&fabric.body),
                    look: Look::Swept(fabric),
                });
            }
        }
    }

    /// A sheet of chain link `length` long from `bottom` to `top` over a
    /// line rising `rise` along it (`chain_link::sheet`), one model for
    /// each size.
    fn fabric(&mut self, length: f32, bottom: f32, top: f32, rise: f32) -> Arc<Swept> {
        let mm = |v: f32| (v / MM).round() as i32;
        let key = (
            "ChainLink",
            mm(length) * 10_000 + mm(rise).clamp(-4999, 4999) + 5000,
            mm(top - bottom) as u32,
        );
        if let Some(found) = self.shared.get(&key) {
            return found.clone();
        }
        let swept = Arc::new(Swept {
            body: chain_link::sheet(length, bottom, top, rise),
            path: vec![Vec3::ZERO, Vec3::X],
            closed: false,
            material: self.material,
            color: self.color,
            variant: None,
            transparency: 0.0,
            cutout: Some(Cutout::ChainLink),
        });
        self.shared.insert(key, swept.clone());
        swept
    }

    /// Square metal pickets with spear tops between `post` (half a post)
    /// from each end of the bay from `a` along `d`, `length` long, from
    /// `bottom` above its bases to `top`.
    #[allow(clippy::too_many_arguments)]
    fn metal_pickets(
        &mut self,
        a: Vec2,
        d: Vec2,
        length: f32,
        post: f32,
        bases: (f32, f32),
        bottom: f32,
        top: f32,
    ) {
        let half = 8.0 * MM;
        let pitch = 114.0 * MM;
        let room = length - post * 2.0;
        let count = (room / pitch).ceil().max(1.0) as usize;
        let step = room / count as f32;
        let tall = top - bottom;
        let swept = self.solid("MetalPicket", tall, 0, || spear(half, tall));
        for i in 0..count {
            let s = post + step * (i as f32 + 0.5);
            let t = s / length;
            let p = a + d * s;
            let base = bases.0 + (bases.1 - bases.0) * t + bottom;
            self.out.push(solid_block(
                "Picket",
                &swept,
                Vec3::new(p.x, base, p.y),
                turn(d),
            ));
        }
    }

    /// A gate between the posts at `hinge` and `latch`: one leaf, or two
    /// meeting in the middle if `double`, hanging level above the ground
    /// under it.
    fn gate(&mut self, hinge: Vec2, latch: Vec2, double: bool) {
        let Some(d) = (latch - hinge).try_normalize() else {
            return;
        };
        let post = self.style.gate_post_half();
        let span = hinge.distance(latch) - post * 2.0;
        if span < 0.3 {
            return;
        }
        let first = hinge + d * post;
        let leaves: Vec<(Vec2, f32, bool)> = if double {
            let w = span / 2.0;
            vec![(first, w, false), (first + d * w, w, true)]
        } else {
            vec![(first, span, false)]
        };
        for (from, width, mirrored) in leaves {
            let width = width - SWING_GAP * 1.5;
            let start = from + d * SWING_GAP;
            // Level, a little above the highest ground under it.
            let ground = (0..=4)
                .map(|k| (self.ground)(start + d * width * k as f32 / 4.0))
                .fold(f32::MIN, f32::max);
            self.leaf(start, d, width, ground, mirrored);
        }
    }

    /// One gate leaf from `start` along `d`, `width` wide, standing on
    /// `ground`; hinged at its start, or at its end if `mirrored`.
    fn leaf(&mut self, start: Vec2, d: Vec2, width: f32, ground: f32, mirrored: bool) {
        let n = d.perp() * self.side;
        let h = self.height;
        let at = |s: f32, y: f32, z: f32| {
            let p = start + d * s + n * z;
            Vec3::new(p.x, ground + y, p.y)
        };
        let k = tone_index(start, 5);
        let wood = self.lying(k);
        let (hinge_s, latch_s) = if mirrored { (width, 0.0) } else { (0.0, width) };
        let bottom = CLEAR * 1.5;
        match self.style {
            Style::Picket | Style::Privacy => {
                let privacy = self.style == Style::Privacy;
                // A frame behind: two rails and a brace rising from the
                // bottom at the hinge to the top at the latch.
                let rail = (38.0 * MM, 89.0 * MM);
                let (low, high) = (bottom + 150.0 * MM, h - 230.0 * MM);
                let z = -rail.0 / 2.0;
                for y in [low, high] {
                    self.out
                        .extend(beam("Gate", at(0.0, y, z), at(width, y, z), rail, &wood));
                }
                self.out.extend(beam(
                    "Gate",
                    at(hinge_s, low, z),
                    at(latch_s, high, z),
                    rail,
                    &wood,
                ));
                let (pw, thick, gap) = if privacy {
                    (140.0 * MM, 16.0 * MM, 6.0 * MM)
                } else {
                    (89.0 * MM, 19.0 * MM, 64.0 * MM)
                };
                let count = ((width + gap) / (pw + gap)).floor().max(1.0) as usize;
                let step = width / count as f32;
                let tall = h - bottom;
                let name = if privacy { "FenceBoard" } else { "Picket" };
                for i in 0..count {
                    let s = step * (i as f32 + 0.5);
                    let k = tone_index(start + d * s, i as u32);
                    let swept = self.solid(name, tall, k, || {
                        extrude(&board_outline(pw, tall, !privacy), thick)
                    });
                    let mut block = solid_block(name, &swept, at(s, bottom, thick / 2.0), turn(d));
                    block.name = "Gate";
                    self.out.push(block);
                }
                self.hardware(at, hinge_s, latch_s, (low, high), -rail.0);
            }
            Style::Ranch | Style::SplitRail => {
                // A five bar gate: two stiles, five rails and a brace.
                let stile = (70.0 * MM, 89.0 * MM);
                let bar = (32.0 * MM, 89.0 * MM);
                let look = self.part(k);
                for s in [stile.1 / 2.0, width - stile.1 / 2.0] {
                    self.out.push(Block {
                        name: "Gate",
                        center: at(s, (bottom + h) / 2.0, 0.0),
                        rotation: turn(d),
                        size: Vec3::new(stile.1, h - bottom, stile.0),
                        look: look.clone(),
                    });
                }
                let inner = (stile.1, width - stile.1);
                for i in 0..5 {
                    let y = bottom + bar.1 / 2.0 + (h - bottom - bar.1) * i as f32 / 4.0;
                    self.out.extend(beam(
                        "Gate",
                        at(inner.0, y, 0.0),
                        at(inner.1, y, 0.0),
                        bar,
                        &wood,
                    ));
                }
                let (hs, ls) = if mirrored {
                    (inner.1, inner.0)
                } else {
                    (inner.0, inner.1)
                };
                self.out.extend(beam(
                    "Gate",
                    at(hs, bottom + bar.1, bar.0),
                    at(ls, h - bar.1, bar.0),
                    bar,
                    &wood,
                ));
                self.hardware(
                    at,
                    hinge_s,
                    latch_s,
                    (bottom + bar.1, h - bar.1),
                    -bar.0 / 2.0,
                );
            }
            Style::Metal => {
                let look = self.part(0);
                let frame = (32.0 * MM, 32.0 * MM);
                let (low, high) = (bottom, h - 110.0 * MM);
                for y in [low, h - 210.0 * MM, high] {
                    self.out.extend(beam(
                        "Gate",
                        at(0.0, y, 0.0),
                        at(width, y, 0.0),
                        frame,
                        &look,
                    ));
                }
                for s in [frame.0 / 2.0, width - frame.0 / 2.0] {
                    let tall = high - low;
                    self.out.push(Block {
                        name: "Gate",
                        center: at(s, (low + high) / 2.0, 0.0),
                        rotation: turn(d),
                        size: Vec3::new(frame.0, tall + frame.1, frame.0),
                        look: look.clone(),
                    });
                }
                let before = self.out.len();
                self.metal_pickets(start, d, width, frame.0, (ground, ground), bottom, h);
                for block in &mut self.out[before..] {
                    block.name = "Gate";
                }
                self.hardware(at, hinge_s, latch_s, (low + 0.1, high - 0.1), -frame.0);
            }
            Style::ChainLink => {
                // A welded frame of 1 5/8 inch pipe, a rail across its
                // middle, the fabric stretched inside it.
                let r = 20.5 * MM;
                let (low, high) = (bottom + r, h - r);
                let upright = turn(d) * Quat::from_rotation_x(-FRAC_PI_2);
                let lying = turn(d) * Quat::from_rotation_y(FRAC_PI_2);
                let pipe = |builder: &mut Self, center: Vec3, rotation: Quat, long: f32, k: u32| {
                    let swept =
                        builder.solid("FencePipe", long + r, 2 + k, || chain_link::pipe(r, long));
                    builder.out.push(Block {
                        name: "Gate",
                        center,
                        rotation,
                        size: size_of(&swept.body),
                        look: Look::Swept(swept),
                    });
                };
                for s in [r, width - r] {
                    pipe(
                        self,
                        at(s, (low + high) / 2.0, 0.0),
                        upright,
                        high - low + r * 2.0,
                        0,
                    );
                }
                for y in [low, (low + high) / 2.0, high] {
                    pipe(self, at(width / 2.0, y, 0.0), lying, width - r * 2.0, 1);
                }
                let fabric = self.fabric(width - r * 4.0, 0.0, high - low - r * 2.0, 0.0);
                let size = size_of(&fabric.body);
                self.out.push(Block {
                    name: "ChainLink",
                    center: at(width / 2.0, (low + high) / 2.0, 0.0),
                    rotation: turn(d),
                    size,
                    look: Look::Swept(fabric),
                });
                self.hardware(at, hinge_s, latch_s, (low + 0.1, high - 0.1), -r);
            }
        }
    }

    /// Two strap hinges at `hinge_s` along a leaf, at the `rails`
    /// heights, and a latch at `latch_s`, on its face `z` across.
    fn hardware(
        &mut self,
        at: impl Fn(f32, f32, f32) -> Vec3,
        hinge_s: f32,
        latch_s: f32,
        rails: (f32, f32),
        z: f32,
    ) {
        let iron = Self::iron();
        let strap = 300.0 * MM;
        let toward = (latch_s - hinge_s).signum();
        for y in [rails.0, rails.1] {
            self.out.extend(beam(
                "Hinge",
                at(hinge_s - toward * 40.0 * MM, y, z - 4.0 * MM),
                at(hinge_s + toward * strap, y, z - 4.0 * MM),
                (6.0 * MM, 32.0 * MM),
                &iron,
            ));
        }
        let y = rails.1 - 120.0 * MM;
        self.out.extend(beam(
            "Latch",
            at(latch_s - toward * 120.0 * MM, y, z - 6.0 * MM),
            at(latch_s + toward * 30.0 * MM, y, z - 6.0 * MM),
            (10.0 * MM, 25.0 * MM),
            &iron,
        ));
    }
}

/// A block drawing `swept` with its foot's middle at `foot`, turned by
/// `rotation` (its body stands on its foot, its middle at the origin's
/// side: see [`centred`]).
fn solid_block(name: &'static str, swept: &Arc<Swept>, foot: Vec3, rotation: Quat) -> Block {
    let size = size_of(&swept.body);
    Block {
        name,
        center: foot + rotation * Vec3::Y * (size.y / 2.0),
        rotation,
        size,
        look: Look::Swept(swept.clone()),
    }
}

/// The size of `body`'s box.
fn size_of(body: &Body) -> Vec3 {
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    (high - low).max(Vec3::splat(0.01))
}

/// `body` moved so the middle of its box is at the origin, as a model's
/// is.
fn centred(mut body: Body) -> Body {
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let middle = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - middle).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    body
}

/// Adds the triangle `a`, `b`, `c` (anticlockwise seen from outside) to
/// `body`, flat-shaded, its texture laid by `uv`.
fn triangle(body: &mut Body, [a, b, c]: [Vec3; 3], uv: impl Fn(Vec3) -> Vec2) {
    let normal = (b - a).cross(c - a).normalize_or_zero();
    for p in [a, b, c] {
        body.indices.push(body.positions.len() as u32);
        body.positions.push(p.into());
        body.normals.push(normal.into());
        body.uvs.push((uv(p) / TILE).into());
    }
}

/// A flat solid: the convex `outline` (anticlockwise, in X and Y) made
/// `depth` thick along Z, round its box's middle. Its texture runs up Y
/// (wood's grain up a picket, along a rail turned to lie).
fn extrude(outline: &[Vec2], depth: f32) -> Body {
    let mut body = Body::default();
    let h = depth / 2.0;
    let front = |p: Vec2| Vec3::new(p.x, p.y, h);
    let back = |p: Vec2| Vec3::new(p.x, p.y, -h);
    let flat = |p: Vec3| Vec2::new(p.x, p.y);
    for i in 1..outline.len().saturating_sub(1) {
        let (a, b, c) = (outline[0], outline[i], outline[i + 1]);
        triangle(&mut body, [front(a), front(b), front(c)], flat);
        triangle(&mut body, [back(a), back(c), back(b)], flat);
    }
    for i in 0..outline.len() {
        let (p, q) = (outline[i], outline[(i + 1) % outline.len()]);
        let side = |v: Vec3| Vec2::new(v.z + v.x, v.y);
        triangle(&mut body, [back(p), back(q), front(q)], side);
        triangle(&mut body, [back(p), front(q), front(p)], side);
    }
    body.pieces.push(
        outline
            .iter()
            .flat_map(|&p| [front(p).into(), back(p).into()])
            .collect(),
    );
    centred(body)
}

/// A solid of square (or oblong) rings stacked up: each (half along X,
/// half along Z, height), from its foot up; a ring of no size is a point.
/// Its texture runs up it.
fn square_stack(section: &[(f32, f32, f32)]) -> Body {
    let mut body = Body::default();
    let ring = |(x, z, y): (f32, f32, f32)| {
        [
            Vec3::new(-x, y, -z),
            Vec3::new(x, y, -z),
            Vec3::new(x, y, z),
            Vec3::new(-x, y, z),
        ]
    };
    for w in section.windows(2) {
        let (low, high) = (ring(w[0]), ring(w[1]));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let face = |p: Vec3| Vec2::new(p.x + p.z, p.y);
            // Anticlockwise seen from outside: round, then up.
            if low[i].distance(low[j]) > 1e-6 {
                triangle(&mut body, [low[j], low[i], high[i]], face);
            }
            if high[i].distance(high[j]) > 1e-6 {
                triangle(&mut body, [low[j], high[i], high[j]], face);
            }
        }
        let mut piece: Vec<[f32; 3]> = low.iter().map(|&p| p.into()).collect();
        piece.extend(high.iter().map(|&p| <[f32; 3]>::from(p)));
        body.pieces.push(piece);
    }
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    if let Some(&last) = section.last() {
        let top = ring(last);
        if top[0].distance(top[1]) > 1e-6 {
            triangle(&mut body, [top[0], top[2], top[1]], flat);
            triangle(&mut body, [top[0], top[3], top[2]], flat);
        }
    }
    if let Some(&first) = section.first() {
        let foot = ring(first);
        triangle(&mut body, [foot[0], foot[1], foot[2]], flat);
        triangle(&mut body, [foot[0], foot[2], foot[3]], flat);
    }
    centred(body)
}

/// A square metal picket `half` across, `tall` from its foot to the
/// point of its spear: a shaft, a collar and a spear head wider than it.
fn spear(half: f32, tall: f32) -> Body {
    let head = 70.0 * MM;
    let shaft = tall - head;
    let wide = half * 1.9;
    square_stack(&[
        (half, half, 0.0),
        (half, half, shaft),
        (half * 1.3, half * 1.3, shaft),
        (half * 1.3, half * 1.3, shaft + 8.0 * MM),
        (half * 0.7, half * 0.7, shaft + 14.0 * MM),
        (wide, half * 0.8, shaft + 30.0 * MM),
        (0.0, 0.0, tall),
    ])
}

/// A picket's or board's face, `width` across and `tall` from its foot:
/// pointed at 45 degrees (a picket), or dog-eared, its top corners cut.
fn board_outline(width: f32, tall: f32, pointed: bool) -> Vec<Vec2> {
    let w = width / 2.0;
    if pointed {
        let point = w;
        vec![
            Vec2::new(-w, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, tall - point),
            Vec2::new(0.0, tall),
            Vec2::new(-w, tall - point),
        ]
    } else {
        let ear = 25.0 * MM;
        vec![
            Vec2::new(-w, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, tall - ear),
            Vec2::new(w - ear, tall),
            Vec2::new(-w + ear, tall),
            Vec2::new(-w, tall - ear),
        ]
    }
}

/// The section of a split rail (`k` of a few): a rough wedge split from a
/// log, about 140 by 105 mm, its bark side rounded.
fn split_section(k: u32) -> Vec<Vec2> {
    let shapes: [&[(f32, f32)]; 3] = [
        &[
            (-55.0, -35.0),
            (50.0, -42.0),
            (58.0, 5.0),
            (30.0, 40.0),
            (-20.0, 44.0),
            (-52.0, 18.0),
        ],
        &[
            (-48.0, -44.0),
            (40.0, -38.0),
            (55.0, -4.0),
            (44.0, 30.0),
            (0.0, 42.0),
            (-56.0, 10.0),
        ],
        &[
            (-60.0, -30.0),
            (20.0, -45.0),
            (52.0, -20.0),
            (50.0, 22.0),
            (8.0, 40.0),
            (-46.0, 30.0),
        ],
    ];
    shapes[(k % 3) as usize]
        .iter()
        .map(|&(x, y)| Vec2::new(x, y) * (1.25 * MM))
        .collect()
}

/// Which of a few tones the piece at `at` (`k` telling apart pieces in
/// one place) gets.
fn tone_index(at: Vec2, k: u32) -> u32 {
    let mut hash = DefaultHasher::new();
    (
        (at.x * 100.0).round() as i32,
        (at.y * 100.0).round() as i32,
        k,
    )
        .hash(&mut hash);
    (hash.finish() % u64::from(TONES)) as u32
}

/// `color` in tone `k`: a little lighter or darker, warmer or cooler;
/// bare or stained wood (`grain`) more so, each board cut from another
/// tree, as a cedar fence is.
fn shade(color: Color3, k: u32, grain: bool) -> Color3 {
    const PAINT: [(f32, f32); TONES as usize] = [
        (1.0, 0.0),
        (0.96, 0.012),
        (1.03, -0.01),
        (0.98, -0.006),
        (1.015, 0.008),
    ];
    const WOOD: [(f32, f32); TONES as usize] = [
        (1.0, 0.0),
        (0.84, 0.04),
        (1.12, -0.03),
        (0.92, -0.02),
        (1.06, 0.05),
    ];
    let (light, warm) = if grain { WOOD } else { PAINT }[(k % TONES) as usize];
    let mix = |c: f32, w: f32| (c * light * (1.0 + w)).clamp(0.0, 1.0);
    Color3::new(mix(color.r, warm), mix(color.g, 0.0), mix(color.b, -warm))
}
