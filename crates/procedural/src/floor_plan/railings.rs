//! Railings on a PlanStair's open sides (world building): a handrail
//! `RailingHeight` above the line of the steps' front edges, two
//! balusters on every step, and a post at each end and at each corner of
//! a landing.
//!
//! `Railing` says which sides get one, seen walking up: Left, Right, Both
//! or None. Straight flights get theirs along both of those sides, and so
//! do an L's and a U's two flights; a landing's open edges (those no
//! flight leaves from) get a level rail on the side they're on. A spiral
//! gets one round its outside, the side away from its post.
//!
//! A **PlanRailing** is one of its own from `Start` to `End` on the plan,
//! standing `Base` up (0: the floor), `Height` tall with balusters at
//! most `Spacing` apart and a post at each end; railings that meet share
//! the post there (the one whose `Start` it is stands it).

use super::stairs::{Flight, Stair};
use super::*;

/// Units across and up: a handrail.
const RAIL: (f32, f32) = (0.3, 0.2);
/// Units across: a baluster.
const BALUSTER: f32 = 0.12;
/// Units across: a post at an end or a corner.
pub(super) const POST: f32 = 0.4;
/// The most units between balusters along a level rail.
const SPACING: f32 = 0.5;

/// A box from `a` to `b` (on the plan, with their heights in Y),
/// `across` wide and `up` tall, square to the line between them.
pub(super) fn beam(
    name: &'static str,
    a: Vec3,
    b: Vec3,
    (across, up): (f32, f32),
    look: &Look,
) -> Option<Block> {
    let flat = Vec2::new(b.x - a.x, b.z - a.z);
    let d = flat.try_normalize()?;
    let pitch = (b.y - a.y).atan2(flat.length());
    Some(Block {
        name,
        center: (a + b) / 2.0,
        rotation: turn(d) * Quat::from_rotation_z(pitch),
        size: Vec3::new((b - a).length(), up, across),
        look: look.clone(),
    })
}

/// `outline` (convex) with each edge moved `by` inward: its corners where
/// the moved edges meet, in the same order.
fn inset(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = outline.len();
    let middle = outline.iter().copied().sum::<Vec2>() / n.max(1) as f32;
    // Each edge's line, moved in: a point on it and its direction.
    let lines: Vec<(Vec2, Vec2)> = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let d = (b - a).normalize_or_zero();
            let mut inward = d.perp();
            if (middle - a).dot(inward) < 0.0 {
                inward = -inward;
            }
            (a + inward * by, d)
        })
        .collect();
    (0..n)
        .map(|i| {
            let ((p, dp), (q, dq)) = (lines[(i + n - 1) % n], lines[i]);
            let cross = dp.perp_dot(dq);
            if cross.abs() < 1e-4 {
                return q;
            }
            p + dp * (q - p).perp_dot(dq) / cross
        })
        .collect()
}

/// Which sides of stairs get a railing, seen walking up them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sides {
    pub left: bool,
    pub right: bool,
}

impl Sides {
    /// From a `PlanStairRailing` item: None, Left, Right or Both.
    pub(super) fn of(value: Option<&Value>) -> Sides {
        let item = match value {
            Some(Value::EnumItem(item)) => item.item.as_str(),
            _ => "None",
        };
        Sides {
            left: matches!(item, "Left" | "Both"),
            right: matches!(item, "Right" | "Both"),
        }
    }

    /// Whether the side towards `left` (the left, or else the right) has
    /// one.
    pub(super) fn has(self, left: bool) -> bool {
        if left { self.left } else { self.right }
    }
}

/// Puts railings' boxes in `out`, `height` above what they guard.
pub(super) struct Rails<'a> {
    pub out: &'a mut Vec<Block>,
    pub look: &'a Look,
    pub height: f32,
    /// The most units between balusters along a level rail.
    pub spacing: f32,
    /// How much higher than `height` over its floor a rail can meet a
    /// post: a riser, where a flight's rail starts a step up from the
    /// floor or landing the post stands on.
    pub climb: f32,
    /// Where posts are already, not to stand two in one place.
    posts: Vec<Vec2>,
}

impl<'a> Rails<'a> {
    pub fn new(out: &'a mut Vec<Block>, look: &'a Look, height: f32) -> Self {
        Self {
            out,
            look,
            height,
            spacing: SPACING,
            climb: 0.0,
            posts: Vec::new(),
        }
    }

    /// A box from `a` to `b` (on the plan, with their heights in Y),
    /// `across` wide and `up` tall.
    fn bar(&mut self, name: &'static str, a: Vec3, b: Vec3, size: (f32, f32)) {
        self.out.extend(beam(name, a, b, size, self.look));
    }

    /// An upright box at `at` from `bottom` to `top`, `across` square.
    fn upright(&mut self, name: &'static str, at: Vec2, (bottom, top): (f32, f32), across: f32) {
        if top - bottom < 0.01 {
            return;
        }
        self.out.push(Block {
            name,
            center: Vec3::new(at.x, (bottom + top) / 2.0, at.y),
            rotation: Quat::IDENTITY,
            size: Vec3::new(across, top - bottom, across),
            look: self.look.clone(),
        });
    }

    /// A post at `at` standing on `floor`, a little taller than the rail.
    pub fn post(&mut self, at: Vec2, floor: f32) {
        if self.posts.iter().any(|p| p.distance(at) < POST) {
            return;
        }
        self.posts.push(at);
        let top = floor + self.height + self.climb + 0.3;
        self.upright("Post", at, (floor, top), POST);
    }

    /// A rail up a flight of steps along the line from `from` going `d`
    /// for `run`: `risers` of `riser` from `base`, the last up to its top.
    pub fn up_flight(
        &mut self,
        from: Vec2,
        d: Vec2,
        run: f32,
        (base, riser, risers): (f32, f32, u32),
    ) {
        let h = self.height;
        let treads = risers.saturating_sub(1);
        if treads == 0 {
            self.level(from, from + d * run, base);
            return;
        }
        let going = run / treads as f32;
        // The line of the steps' front edges: a riser up at the foot, the
        // top at the end.
        let nose = |x: f32| base + riser + x * riser / going;
        for k in 0..treads {
            let tread = base + (k + 1) as f32 * riser;
            for part in [0.25, 0.75] {
                let x = going * (k as f32 + part);
                self.upright("Baluster", from + d * x, (tread, nose(x) + h), BALUSTER);
            }
        }
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        self.bar(
            "Handrail",
            lift(from, nose(0.0) + h),
            lift(from + d * run, nose(run) + h),
            RAIL,
        );
    }

    /// A level rail from `a` to `b` over a floor at `floor`.
    pub fn level(&mut self, a: Vec2, b: Vec2, floor: f32) {
        self.sloped(a, b, (floor, floor));
    }

    /// A rail from `a` to `b` over a floor rising evenly from `floors.0`
    /// at `a` to `floors.1` at `b`: balusters upright between.
    pub fn sloped(&mut self, a: Vec2, b: Vec2, floors: (f32, f32)) {
        let length = a.distance(b);
        if length < 0.05 {
            return;
        }
        let floor = |t: f32| floors.0 + (floors.1 - floors.0) * t;
        let gaps = (length / self.spacing).ceil().max(1.0) as u32;
        for k in 1..gaps {
            let t = k as f32 / gaps as f32;
            let at = a.lerp(b, t);
            self.upright("Baluster", at, (floor(t), floor(t) + self.height), BALUSTER);
        }
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y + self.height, p.y);
        self.bar("Handrail", lift(a, floors.0), lift(b, floors.1), RAIL);
    }

    /// The rails round a convex landing's `open` edges (each with whether
    /// it's on the left) on the `sides` asked for, at `floor`, kept inside
    /// `outline`.
    pub fn round_landing(
        &mut self,
        outline: &[Vec2],
        open: &[(Vec2, Vec2, bool)],
        floor: f32,
        sides: Sides,
    ) {
        // The rails run between posts at the corners of the outline moved
        // in half a post, so where two meet they meet at one post.
        let moved = inset(outline, POST / 2.0);
        let corner = |p: Vec2| {
            outline
                .iter()
                .position(|c| c.distance(p) < 1e-3)
                .map(|i| moved[i])
        };
        for &(a, b, left) in open {
            if !sides.has(left) {
                continue;
            }
            let (Some(a), Some(b)) = (corner(a), corner(b)) else {
                continue;
            };
            self.post(a, floor);
            self.post(b, floor);
            self.level(a, b, floor);
        }
    }
}

/// One PlanRailing, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Railing {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    /// Units up it stands, on the plan, at its `start`, and how much
    /// higher its `end` stands (a sloping railing).
    pub base: f32,
    pub rise: f32,
    pub height: f32,
    pub spacing: f32,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

/// What `railing` makes, on the plan: a post at its `Start` (and at its
/// `End`, unless another of `plan`'s railings starts there), balusters
/// between and a handrail, sloping if its ends stand at different heights.
pub fn railing_blocks(plan: &Plan, railing: &Railing) -> Vec<Block> {
    let look = part(railing.material, railing.color, 0.0).with_variant(railing.variant.as_deref());
    let mut out = Vec::new();
    if railing.start.distance(railing.end) < 0.1 {
        return out;
    }
    let mut rails = Rails::new(&mut out, &look, railing.height);
    rails.spacing = railing.spacing;
    let shared = plan
        .railings
        .iter()
        .any(|other| other.id != railing.id && other.start.distance(railing.end) <= JOIN);
    let top = railing.base + railing.rise;
    rails.post(railing.start, railing.base);
    if !shared {
        rails.post(railing.end, top);
    }
    rails.sloped(railing.start, railing.end, (railing.base, top));
    out
}

/// The railings of straight stairs placed as `f` says, from `from` going
/// `d` for `run`, `w` wide.
pub(super) fn straight(
    rails: &mut Rails,
    stair: &Stair,
    f: &Flight,
    (from, d, run): (Vec2, Vec2, f32),
) {
    let sides = stair.railing;
    let inset = stair.width / 2.0 - POST / 2.0;
    for left in [true, false] {
        if !sides.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let foot = from + toward * inset;
        let top = foot + d * run;
        if f.trim.0 == 0.0 {
            rails.post(foot, f.base);
        }
        // At the top: on the floor above, or a newel on the landing that
        // the rails round it meet.
        rails.post(top, f.top());
        rails.up_flight(foot, d, run, (f.base, f.riser, f.risers));
    }
    if let Some(landing) = &f.landing {
        rails.round_landing(landing, &f.landing_edges, f.top(), sides);
    }
}

/// The railings of one of an L's or U's flights: from `from` going `d`
/// for `length`, `treads` steps of `riser` from `lift`.
pub(super) fn turning_flight(
    rails: &mut Rails,
    stair: &Stair,
    (from, d, length): (Vec2, Vec2, f32),
    (treads, lift, riser): (u32, f32, f32),
    (foot, top): (bool, bool),
) {
    let inset = stair.width / 2.0 - POST / 2.0;
    for left in [true, false] {
        if !stair.railing.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let at = from + toward * inset;
        if foot {
            rails.post(at, lift);
        }
        if top {
            rails.post(at + d * length, lift + (treads + 1) as f32 * riser);
        }
        rails.up_flight(at, d, length, (lift, riser, treads + 1));
    }
}

/// The railing round a spiral's outside: through `ends` (each tread's
/// outer end and its top), on the side away from its post.
pub(super) fn spiral(rails: &mut Rails, stair: &Stair, ends: &[(Vec2, f32)]) {
    // Winding left, its post is on the left going up.
    if !stair.railing.has(!stair.turn_left) {
        return;
    }
    let h = rails.height;
    for &(at, top) in ends {
        rails.upright("Baluster", at, (top, top + h), BALUSTER);
    }
    for pair in ends.windows(2) {
        let lift = |(p, y): (Vec2, f32)| Vec3::new(p.x, y + h, p.y);
        let (a, b) = (lift(pair[0]), lift(pair[1]));
        // Each a little longer, so they overlap where they turn rather
        // than leave a notch on the outside.
        let longer = (b - a).normalize_or_zero() * RAIL.0 / 2.0;
        rails.bar("Handrail", a - longer, b + longer, RAIL);
    }
    if let (Some(&(first, low)), Some(&(last, high))) = (ends.first(), ends.last()) {
        rails.post(first, low);
        rails.post(last, high);
    }
}

/// How far in from a spiral's outer edge its railing stands.
pub(super) const SPIRAL_INSET: f32 = POST / 2.0;
