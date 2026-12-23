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
const POST: f32 = 0.4;
/// The most units between balusters along a level rail.
const SPACING: f32 = 0.5;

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
    fn has(self, left: bool) -> bool {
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
            posts: Vec::new(),
        }
    }

    /// A box from `a` to `b` (on the plan, with their heights in Y),
    /// `across` wide and `up` tall.
    fn bar(&mut self, name: &'static str, a: Vec3, b: Vec3, (across, up): (f32, f32)) {
        let flat = Vec2::new(b.x - a.x, b.z - a.z);
        let along = flat.length();
        let Some(d) = flat.try_normalize() else {
            return;
        };
        let pitch = (b.y - a.y).atan2(along);
        self.out.push(Block {
            name,
            center: (a + b) / 2.0,
            rotation: turn(d) * Quat::from_rotation_z(pitch),
            size: Vec3::new((b - a).length(), up, across),
            look: self.look.clone(),
        });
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
        self.upright("Post", at, (floor, floor + self.height + 0.3), POST);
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
        let length = a.distance(b);
        if length < 0.05 {
            return;
        }
        let gaps = (length / self.spacing).ceil().max(1.0) as u32;
        for k in 1..gaps {
            let at = a.lerp(b, k as f32 / gaps as f32);
            self.upright("Baluster", at, (floor, floor + self.height), BALUSTER);
        }
        let lift = |p: Vec2| Vec3::new(p.x, floor + self.height, p.y);
        self.bar("Handrail", lift(a), lift(b), RAIL);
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
        let middle = outline.iter().copied().sum::<Vec2>() / outline.len().max(1) as f32;
        for &(a, b, left) in open {
            if !sides.has(left) {
                continue;
            }
            let Some(along) = (b - a).try_normalize() else {
                continue;
            };
            let mut inward = along.perp();
            if (middle - a).dot(inward) < 0.0 {
                inward = -inward;
            }
            let (a, b) = (
                a + inward * POST / 2.0 + along * POST / 2.0,
                b + inward * POST / 2.0 - along * POST / 2.0,
            );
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
    /// Units up it stands, on the plan.
    pub base: f32,
    pub height: f32,
    pub spacing: f32,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

/// What `railing` makes, on the plan: a post at its `Start` (and at its
/// `End`, unless another of `plan`'s railings starts there), balusters
/// between and a level handrail.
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
    rails.post(railing.start, railing.base);
    if !shared {
        rails.post(railing.end, railing.base);
    }
    rails.level(railing.start, railing.end, railing.base);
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
        if f.landing.is_none() {
            rails.post(top, f.top());
        }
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
        rails.bar("Handrail", lift(pair[0]), lift(pair[1]), RAIL);
    }
    if let (Some(&(first, low)), Some(&(last, high))) = (ends.first(), ends.last()) {
        rails.post(first, low);
        rails.post(last, high);
    }
}

/// How far in from a spiral's outer edge its railing stands.
pub(super) const SPIRAL_INSET: f32 = POST / 2.0;
