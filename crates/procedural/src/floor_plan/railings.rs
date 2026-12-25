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
//!
//! They're built as a porch or deck railing is ([`parts`]): a cap rail on
//! a sub-rail, a bottom rail off the floor along level and sloping runs,
//! balusters evenly spaced between the posts' faces, and posts with a
//! base trim and a cap, every piece its own tone with its grain along it.

use axcenity_mesh_edit::profile::{Moulding, Sweep};

use super::stairs::{Flight, Stair};
use super::*;

mod parts;

/// Units across and up: a handrail drawn as a box (not swept).
const RAIL: (f32, f32) = (0.33, parts::TOP_DEPTH);
/// Units across: a baluster, 38 mm square (a 2x2).
const BALUSTER: f32 = 38.0 / 350.0;
/// Units across: a post at an end or a corner (a 6x6, 140 mm).
pub(super) const POST: f32 = 0.4;
/// How far in from the edge of what it guards a railing's line stands:
/// half a post's foot, so its posts stand wholly on the floor or step.
pub(super) const INSET: f32 = parts::FOOT;
/// The most units between balusters' middles along a stair's rail: with
/// 38 mm balusters a 98 mm gap, under the 100 mm a building code allows.
const SPACING: f32 = 0.39;
/// Units from a wall's face to the middle of a handrail on it: a 0.15
/// gap for the hand, and half the rail.
const OFF_WALL: f32 = 0.3;
/// Units a wall handrail reaches on, level, past the top step (12 inches
/// in a building code's terms).
const TOP_REACH: f32 = 0.9;
/// The most units between a wall handrail's brackets.
const BRACKETS: f32 = 4.0;
/// The farthest a wall's face can be from the side of stairs for a
/// handrail to go on it.
const WALL_NEAR: f32 = 1.0;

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

/// Puts railings' boxes in `out`, `height` above what they guard. Its
/// handrails go in when it's dropped (at the end of the scope it was made
/// in), each run of them that meets end to end swept as one round rail.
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
    /// Where posts are already, not to stand two in one place, and
    /// which of `out` each is (turned square to its rails at the end).
    posts: Vec<(Vec2, usize)>,
    /// Each handrail stretch so far (the middle of the cap's top), from
    /// one point to another.
    lines: Vec<(Vec3, Vec3)>,
    /// Each bottom rail stretch so far (the middle of its underside).
    bottoms: Vec<(Vec3, Vec3)>,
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
            lines: Vec::new(),
            bottoms: Vec::new(),
        }
    }

    /// A stretch of handrail (its centre line) from `a` to `b`.
    fn rail(&mut self, a: Vec3, b: Vec3) {
        if a.distance(b) > 0.01 {
            self.lines.push((a, b));
        }
    }

    /// An upright box at `at` from `bottom` to `top`, `across` square,
    /// square to `facing` on the plan: a baluster, its tone and grain its
    /// own.
    fn upright(
        &mut self,
        name: &'static str,
        at: Vec2,
        (bottom, top): (f32, f32),
        across: f32,
        facing: Vec2,
    ) {
        if top - bottom < 0.01 {
            return;
        }
        // Not through a post.
        let clear = parts::FOOT + across / 2.0;
        if name == "Baluster" && self.posts.iter().any(|(p, _)| p.distance(at) < clear) {
            return;
        }
        let mut look = self.look.clone();
        if let Look::Part { color, place, .. } = &mut look {
            *color = parts::tone(*color, at, 1);
            *place = Some(parts::grain_shift(at));
        }
        self.out.push(Block {
            name,
            center: Vec3::new(at.x, (bottom + top) / 2.0, at.y),
            rotation: turn(facing.try_normalize().unwrap_or(Vec2::X)),
            size: Vec3::new(across, top - bottom, across),
            look,
        });
    }

    /// A post at `at` standing on `floor`, a little taller than the rail,
    /// with a base trim and a cap.
    pub fn post(&mut self, at: Vec2, floor: f32) {
        if self.posts.iter().any(|(p, _)| p.distance(at) < POST) {
            return;
        }
        self.posts.push((at, self.out.len()));
        let top = floor + self.height + self.climb + 0.3;
        self.out.push(parts::post(
            at,
            (floor, top),
            POST / 2.0,
            Vec2::X,
            self.look,
        ));
    }

    /// A stretch of bottom rail (the middle of its underside) from `a` to
    /// `b`.
    fn bottom(&mut self, a: Vec3, b: Vec3) {
        if a.distance(b) > 0.01 {
            self.bottoms.push((a, b));
        }
    }

    /// A rail up a flight of steps along the line from `from` going `d`
    /// for `run`: `risers` of `riser` from `base`, the last up to its top.
    /// The rail starts `reach.0` before `from` and ends `reach.1` past
    /// the top (less if negative), along the slope: into a post standing
    /// on the floor in front of the first riser, or one on the top tread.
    pub fn up_flight(
        &mut self,
        from: Vec2,
        d: Vec2,
        run: f32,
        (base, riser, risers): (f32, f32, u32),
        reach: (f32, f32),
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
        // Up into the rail's underside: its depth square to the slope is
        // taller upright.
        let under = parts::TOP_DEPTH * (riser.hypot(going) / going) - parts::INTO_RAIL;
        for k in 0..treads {
            let tread = base + (k + 1) as f32 * riser;
            for part in [0.25, 0.75] {
                let x = going * (k as f32 + part);
                self.upright(
                    "Baluster",
                    from + d * x,
                    (tread, nose(x) + h - under),
                    BALUSTER,
                    d,
                );
            }
        }
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let (a, b) = (-reach.0, run + reach.1);
        self.rail(
            lift(from + d * a, nose(a) + h),
            lift(from + d * b, nose(b) + h),
        );
    }

    /// A level rail from `a` to `b` over a floor at `floor`.
    pub fn level(&mut self, a: Vec2, b: Vec2, floor: f32) {
        self.sloped(a, b, (floor, floor));
    }

    /// A rail from `a` to `b` (posts' middles) over a floor rising evenly
    /// from `floors.0` at `a` to `floors.1` at `b`: a bottom rail off the
    /// floor, held up by a block in the middle of a long run, and
    /// balusters upright between the rails, evenly spaced from one post's
    /// face to the other's, at most `spacing` apart.
    pub fn sloped(&mut self, a: Vec2, b: Vec2, floors: (f32, f32)) {
        let length = a.distance(b);
        if length < 0.05 {
            return;
        }
        let d = (b - a) / length;
        let floor = |t: f32| floors.0 + (floors.1 - floors.0) * t;
        // A rail square to the slope is deeper upright.
        let upright = ((floors.1 - floors.0).hypot(length) / length).max(1.0);
        let (from, to) = if length > POST * 2.0 {
            (POST / 2.0, length - POST / 2.0)
        } else {
            (0.0, length)
        };
        let span = to - from;
        let most = self.spacing.max(BALUSTER + 0.02);
        let n = ((span - most + BALUSTER) / most).ceil().max(0.0) as u32;
        let gap = (span - n as f32 * BALUSTER) / (n + 1) as f32;
        let bottom = parts::BOTTOM_GAP + parts::BOTTOM.1 * upright - parts::INTO_RAIL;
        let top = self.height - parts::TOP_DEPTH * upright + parts::INTO_RAIL;
        for k in 0..n {
            let x = from + gap * (k + 1) as f32 + BALUSTER * (k as f32 + 0.5);
            let t = x / length;
            let at = a + d * x;
            self.upright(
                "Baluster",
                at,
                (floor(t) + bottom, floor(t) + top),
                BALUSTER,
                d,
            );
        }
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        self.rail(
            lift(a, floors.0 + self.height),
            lift(b, floors.1 + self.height),
        );
        if top - bottom > 0.3 {
            self.bottom(
                lift(a, floors.0 + parts::BOTTOM_GAP),
                lift(b, floors.1 + parts::BOTTOM_GAP),
            );
            // A block under the middle of each stretch longer than
            // SUPPORTED, so the rail doesn't sag.
            let blocks = (span / parts::SUPPORTED).floor() as u32;
            for k in 1..=blocks {
                let x = from + span * k as f32 / (blocks + 1) as f32;
                let at = a + d * x;
                let t = x / length;
                self.out.push(Block {
                    name: "Support",
                    center: Vec3::new(at.x, floor(t) + parts::BOTTOM_GAP / 2.0, at.y),
                    rotation: turn(d),
                    size: Vec3::new(
                        parts::BOTTOM.0,
                        parts::BOTTOM_GAP + 0.01,
                        parts::BOTTOM.0 * 0.8,
                    ),
                    look: self.look.clone(),
                });
            }
        }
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
        // in half a post's foot, so where two meet they meet at one post.
        let moved = inset(outline, INSET);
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

impl Rails<'_> {
    /// A handrail on the wall beside a flight: the flight from `from`
    /// going `d` for `run` (`risers` of `riser` from `base`), with its
    /// side's edge at `edge` and the wall's face `face` farther out
    /// (`toward`). At a floor (`floors`: at the foot, at the top) it
    /// reaches on past the steps, a tread at the foot and level at the
    /// top, and each end returns into the wall. Brackets hold it.
    fn on_wall(
        &mut self,
        (edge, d, run): (Vec2, Vec2, f32),
        (toward, face): (Vec2, f32),
        (base, riser, risers): (f32, f32, u32),
        floors: (bool, bool),
    ) {
        let treads = risers.saturating_sub(1).max(1);
        let going = run / treads as f32;
        let h = self.height;
        let line = edge + toward * (face - OFF_WALL);
        let nose = |x: f32| base + riser + x * riser / going;
        let at = |x: f32, y: f32| {
            let p = line + d * x;
            Vec3::new(p.x, y, p.y)
        };
        let into_wall = |p: Vec3| p + Vec3::new(toward.x, 0.0, toward.y) * OFF_WALL;
        let mut path = Vec::new();
        let foot = if floors.0 {
            at(-going, nose(-going) + h)
        } else {
            at(0.0, nose(0.0) + h)
        };
        path.push(into_wall(foot));
        path.push(foot);
        let top = at(run, nose(run) + h);
        path.push(top);
        let end = if floors.1 {
            let end = at(run + TOP_REACH, top.y);
            path.push(end);
            end
        } else {
            top
        };
        path.push(into_wall(end));
        // Brackets from the wall up under the rail, along the slope.
        let n = (run / BRACKETS).ceil().max(1.0) as u32;
        for k in 0..=n {
            let x = run * k as f32 / n as f32;
            let under = at(x, nose(x) + h - 0.2);
            self.out.extend(beam(
                "Bracket",
                under,
                into_wall(under),
                (0.1, 0.1),
                self.look,
            ));
        }
        let rail = sweeps::profile_of(Moulding::HandrailRound);
        match sweeps::swept("Handrail", &rail, &path, &sweeps::open(), self.look) {
            Some(rail) => self.out.push(along_grain(rail)),
            None => {
                for w in path.windows(2) {
                    self.out
                        .extend(beam("Handrail", w[0], w[1], RAIL, self.look));
                }
            }
        }
    }
}

/// How far out from the side of stairs (the edge at `edge` going `d` for
/// `run`, out `toward`) the face of a wall in `walls` beside it is, if one
/// runs along most of it within [`WALL_NEAR`].
fn wall_beside(
    walls: &[(Vec2, Vec2, f32)],
    (edge, d, run): (Vec2, Vec2, f32),
    toward: Vec2,
) -> Option<f32> {
    walls
        .iter()
        .filter_map(|&(a, b, thickness)| {
            let along = (b - a).normalize_or_zero();
            if along.perp_dot(d).abs() > 0.02 {
                return None;
            }
            let face = (a - edge).dot(toward) - thickness / 2.0;
            if !(-0.05..=WALL_NEAR).contains(&face) {
                return None;
            }
            let (ta, tb) = ((a - edge).dot(d), (b - edge).dot(d));
            let covered = ta.max(tb).min(run) - ta.min(tb).max(0.0);
            (covered >= run * 0.7).then_some(face.max(0.0))
        })
        .min_by(f32::total_cmp)
}

/// A wall handrail on each side of a flight that has no railing but a
/// wall beside it (with the stairs' `WallHandrail` on).
fn wall_rails(
    rails: &mut Rails,
    stair: &Stair,
    (from, d, run): (Vec2, Vec2, f32),
    steps: (f32, f32, u32),
    floors: (bool, bool),
) {
    if !stair.wall_handrail {
        return;
    }
    for left in [true, false] {
        if stair.railing.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let edge = from + toward * stair.width / 2.0;
        if let Some(face) = wall_beside(&stair.walls, (edge, d, run), toward) {
            rails.on_wall((edge, d, run), (toward, face), steps, floors);
        }
    }
}

// `Drop` runs when a `Rails` goes out of scope, so every way of making
// railings ends with its handrails swept, without a call to forget.
impl Drop for Rails<'_> {
    fn drop(&mut self) {
        // Rails that end level with each other in one post (a flight's at
        // the corner of its landing) carry on into each other there.
        let ends: Vec<Vec3> = self.lines.iter().flat_map(|&(a, b)| [a, b]).collect();
        let loose: Vec<Vec3> = ends
            .iter()
            .copied()
            .filter(|&p| ends.iter().filter(|q| q.distance(p) < 0.01).count() == 1)
            .collect();
        for (i, &a) in loose.iter().enumerate() {
            for &b in &loose[i + 1..] {
                let flat = Vec2::new(b.x - a.x, b.z - a.z);
                if flat.length() < POST && (b.y - a.y).abs() < 0.01 {
                    self.lines.push((a, b));
                }
            }
        }
        // Each post square to the first rail that meets it.
        for &(at, index) in &self.posts {
            let along = self.lines.iter().find_map(|&(a, b)| {
                let (a2, b2) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                let near = a2.distance(at) < POST || b2.distance(at) < POST;
                near.then(|| (b2 - a2).try_normalize()).flatten()
            });
            if let (Some(along), Some(post)) = (along, self.out.get_mut(index)) {
                post.rotation = turn(along);
            }
        }
        let rails = [
            ("Handrail", parts::top_rail_profile(), &self.lines, RAIL, 2),
            (
                "BottomRail",
                parts::bottom_rail_profile(),
                &self.bottoms,
                parts::BOTTOM,
                3,
            ),
        ];
        let mut made = Vec::new();
        for (name, profile, lines, (across, up), k) in rails {
            for (path, closed) in sweeps::runs(lines) {
                let how = Sweep {
                    closed,
                    ..sweeps::open()
                };
                let first = path.first().map_or(Vec2::ZERO, |p| Vec2::new(p.x, p.z));
                let mut look = self.look.clone();
                if let Look::Part { color, .. } = &mut look {
                    *color = parts::tone(*color, first, k);
                }
                match sweeps::swept(name, &profile, &path, &how, &look) {
                    Some(rail) => made.push(along_grain(rail)),
                    // Not a plain part's look, or it can't be swept: a box
                    // along each stretch, under its line (the top rail) or
                    // over it (the bottom one).
                    None => {
                        let mut stretches: Vec<(Vec3, Vec3)> =
                            path.windows(2).map(|w| (w[0], w[1])).collect();
                        if closed && let (Some(&a), Some(&b)) = (path.last(), path.first()) {
                            stretches.push((a, b));
                        }
                        let lift = if name == "Handrail" { -up } else { up } / 2.0;
                        let lift = Vec3::new(0.0, lift, 0.0);
                        for (a, b) in stretches {
                            made.extend(beam(name, a + lift, b + lift, (across, up), &look));
                        }
                    }
                }
            }
        }
        self.out.append(&mut made);
    }
}

/// `block` (a swept rail) with its built-in Wood's grain along it.
fn along_grain(mut block: Block) -> Block {
    if let Look::Swept(swept) = &mut block.look {
        parts::grain_along(std::sync::Arc::make_mut(swept));
    }
    block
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
    drop(rails);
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
    let inset = stair.width / 2.0 - INSET;
    for left in [true, false] {
        if !sides.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let foot = from + toward * inset;
        let top = foot + d * run;
        // At the foot, on the floor in front of the first riser, all of it
        // on the floor.
        let mut reach = (0.0, 0.0);
        if f.trim.0 == 0.0 {
            rails.post(foot - d * parts::FOOT, f.base);
            reach.0 = parts::FOOT;
        }
        match &f.landing {
            // A newel on the landing, where the rails round it meet.
            Some(_) => rails.post(top + d * parts::FOOT, f.top()),
            // On the top tread, all of it on the step (whether or not a
            // floor carries on past it), the rail into its middle.
            None if f.risers >= 2 => {
                rails.post(top - d * parts::FOOT, f.top() - f.riser);
                reach.1 = -parts::FOOT;
            }
            None => rails.post(top, f.top()),
        }
        rails.up_flight(foot, d, run, (f.base, f.riser, f.risers), reach);
    }
    wall_rails(
        rails,
        stair,
        (from, d, run),
        (f.base, f.riser, f.risers),
        (f.trim.0 == 0.0, f.landing.is_none()),
    );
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
    let inset = stair.width / 2.0 - INSET;
    for left in [true, false] {
        if !stair.railing.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let at = from + toward * inset;
        // Its foot's post stands in front of its first riser, on the floor
        // or the landing; the last flight's top post on its top tread, and
        // the first's on the landing it arrives at, all of each on what it
        // stands on.
        let mut reach = (0.0, 0.0);
        if foot {
            rails.post(at - d * parts::FOOT, lift);
            reach.0 = parts::FOOT;
        }
        if top && lift > 0.0 && treads > 0 {
            rails.post(
                at + d * (length - parts::FOOT),
                lift + treads as f32 * riser,
            );
            reach.1 = -parts::FOOT;
        } else if top {
            rails.post(
                at + d * (length + parts::FOOT),
                lift + (treads + 1) as f32 * riser,
            );
        }
        rails.up_flight(at, d, length, (lift, riser, treads + 1), reach);
    }
    // At a floor where it has posts at both ends: the first flight's
    // foot, the second's top.
    wall_rails(
        rails,
        stair,
        (from, d, length),
        (lift, riser, treads + 1),
        (foot && lift == 0.0, top && lift > 0.0),
    );
}

/// The railing round a spiral's outside: through `ends` (each tread's
/// outer end and its top), on the side away from its post.
pub(super) fn spiral(rails: &mut Rails, stair: &Stair, ends: &[(Vec2, f32)]) {
    // Winding left, its post is on the left going up.
    if !stair.railing.has(!stair.turn_left) {
        return;
    }
    let h = rails.height;
    for (i, &(at, top)) in ends.iter().enumerate() {
        let next = ends.get(i + 1).or(ends.get(i.wrapping_sub(1)));
        let facing = next.map_or(Vec2::X, |&(p, _)| p - at);
        rails.upright(
            "Baluster",
            at,
            (top, top + h - parts::TOP_DEPTH + parts::INTO_RAIL),
            BALUSTER,
            facing,
        );
    }
    for pair in ends.windows(2) {
        let lift = |(p, y): (Vec2, f32)| Vec3::new(p.x, y + h, p.y);
        rails.rail(lift(pair[0]), lift(pair[1]));
    }
    if let (Some(&(first, low)), Some(&(last, high))) = (ends.first(), ends.last()) {
        rails.post(first, low);
        rails.post(last, high);
    }
}

/// How far in from a spiral's outer edge its railing stands.
/// A little more than [`INSET`]: its posts stand square to a rail that
/// turns, so their corners reach further out.
pub(super) const SPIRAL_INSET: f32 = INSET * 1.25;
