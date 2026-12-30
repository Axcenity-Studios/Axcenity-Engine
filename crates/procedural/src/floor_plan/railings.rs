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
mod styles;

pub use styles::Style;

/// Units across and up: a handrail drawn as a box (not swept).
const RAIL: (f32, f32) = (0.33, parts::TOP_DEPTH);
/// Units across: a post at an end or a corner (a 6x6, 140 mm).
pub(super) const POST: f32 = 0.4;
/// Units thick: the unseen wall under a handrail that stops people
/// (`RailGuard`).
const GUARD: f32 = 0.1;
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

/// Puts railings' pieces in `out`, `height` above what they guard, built
/// as its `style` says. Its rails go in when it's dropped (at the end of
/// the scope it was made in), each run of them that meets end to end
/// swept as one.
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
    pub style: Style,
    /// Where posts are already (on the plan, and the floor they stand
    /// on), not to stand two in one place, and which of `out` each is
    /// (turned square to its rails at the end).
    posts: Vec<(Vec3, usize)>,
    /// Each handrail stretch so far (the middle of its top), from one
    /// point to another.
    lines: Vec<(Vec3, Vec3)>,
    /// Each bottom rail stretch so far (the middle of its underside).
    bottoms: Vec<(Vec3, Vec3)>,
    /// Each cable's or mid rail's stretch so far (its middle).
    cables: Vec<(Vec3, Vec3)>,
    /// Turned balusters made so far, by their height in millimetres: one
    /// model for each height, shared.
    turned: Vec<(u32, Look, Vec3, Vec3)>,
}

impl<'a> Rails<'a> {
    pub fn new(out: &'a mut Vec<Block>, look: &'a Look, height: f32) -> Self {
        Self {
            out,
            look,
            height,
            spacing: SPACING,
            climb: 0.0,
            style: Style::Porch,
            posts: Vec::new(),
            lines: Vec::new(),
            bottoms: Vec::new(),
            cables: Vec::new(),
            turned: Vec::new(),
        }
    }

    fn kit(&self) -> &'static styles::Kit {
        self.style.kit()
    }

    /// A stretch of handrail (its centre line) from `a` to `b`.
    fn rail(&mut self, a: Vec3, b: Vec3) {
        if a.distance(b) > 0.01 {
            self.lines.push((a, b));
        }
    }

    /// Whether a post stands within `by` of `at` on the plan, on a floor
    /// near `floor` (a path can come back over a spot higher up).
    fn post_near(&self, at: Vec2, floor: f32, by: f32) -> bool {
        self.posts.iter().any(|(p, _)| {
            Vec2::new(p.x, p.z).distance(at) < by && (p.y - floor).abs() < self.height / 2.0
        })
    }

    /// The most units between balusters' middles: `spacing`, and for any
    /// style but Porch (whose saved railings keep theirs) no more than a
    /// 98 mm gap between them.
    fn most_apart(&self, across: f32) -> f32 {
        let most = self.spacing.max(across + 0.02);
        if self.style == Style::Porch {
            most
        } else {
            most.min(across + 98.0 / 350.0)
        }
    }

    /// An upright piece of the style's infill at `at` from `bottom` to
    /// `top`, square to `facing` on the plan: a baluster or a picket, its
    /// tone and grain its own if wood. Lines and panels make none.
    fn baluster(&mut self, at: Vec2, (bottom, top): (f32, f32), facing: Vec2) {
        let kit = self.kit();
        let infill = match kit.infill {
            // On a spiral, a style of lines or panels has pickets.
            styles::Infill::Cables { .. } | styles::Infill::Glass { .. } => {
                styles::Infill::Pickets(19.0 / 350.0)
            }
            styles::Infill::MidRail => styles::Infill::Pickets(2.0 * styles::PIPE),
            infill => infill,
        };
        let (styles::Infill::Square(across)
        | styles::Infill::Turned(across)
        | styles::Infill::Pickets(across)) = infill
        else {
            return;
        };
        if top - bottom < 0.01 {
            return;
        }
        // Not through a post.
        if self.post_near(at, bottom, parts::FOOT + across / 2.0) {
            return;
        }
        let rotation = turn(facing.try_normalize().unwrap_or(Vec2::X));
        if let styles::Infill::Turned(across) = infill
            && let Look::Part {
                material,
                color,
                variant,
                ..
            } = self.look
        {
            let key = ((top - bottom) * 350.0).round() as u32;
            let made = match self.turned.iter().find(|(k, ..)| *k == key) {
                Some(made) => made.clone(),
                None => {
                    let section = styles::turned_section(across / 2.0, key as f32 / 350.0);
                    let (look, middle, size) = parts::upright_solid(
                        &section,
                        *material,
                        parts::tone(*color, Vec2::ZERO, 1),
                        variant.clone(),
                    );
                    self.turned.push((key, look, middle, size));
                    self.turned[self.turned.len() - 1].clone()
                }
            };
            let (_, look, middle, size) = made;
            self.out.push(Block {
                name: "Baluster",
                center: Vec3::new(at.x, bottom, at.y) + rotation * middle,
                rotation,
                size,
                look,
            });
            return;
        }
        let mut look = styles::finished(self.look, kit.fill);
        if let (styles::Infill::Square(_), Look::Part { color, place, .. }) = (infill, &mut look) {
            *color = parts::tone(*color, at, 1);
            *place = Some(parts::grain_shift(at));
        }
        self.out.push(Block {
            name: "Baluster",
            center: Vec3::new(at.x, (bottom + top) / 2.0, at.y),
            rotation,
            size: Vec3::new(across, top - bottom, across),
            look,
        });
    }

    /// A post at `at` standing on `floor`, a little taller than the rail
    /// (or as tall, for a metal one), shaped as the style's are.
    pub fn post(&mut self, at: Vec2, floor: f32) {
        let rail = floor + self.height;
        self.post_to(at, floor, (rail, rail + self.climb));
    }

    /// A post at `at` standing on `floor`, its top rails meeting it from
    /// `rails.0` up to `rails.1` (their tops' heights).
    fn post_to(&mut self, at: Vec2, floor: f32, rails: (f32, f32)) {
        if self.post_near(at, floor, POST) {
            return;
        }
        let kit = self.kit();
        let section = styles::post_section(
            kit.post,
            kit.post_half,
            rails.1 + kit.above - floor,
            (rails.0 - floor, rails.1 - floor),
        );
        self.posts
            .push((Vec3::new(at.x, floor, at.y), self.out.len()));
        let look = styles::finished(self.look, kit.frame);
        self.out
            .push(parts::post(at, floor, &section, Vec2::X, &look));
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
        let kit = self.kit();
        let going = run / treads as f32;
        // The line of the steps' front edges: a riser up at the foot, the
        // top at the end.
        let nose = |x: f32| base + riser + x * riser / going;
        let slope = riser.hypot(going) / going;
        let (a, b) = (-reach.0, run + reach.1);
        let lift = |x: f32, y: f32| {
            let p = from + d * x;
            Vec3::new(p.x, y, p.y)
        };
        if kit.infill.upright() {
            // Up into the rail's underside: its depth square to the slope
            // is taller upright.
            let under = kit.top.depth * slope - parts::INTO_RAIL;
            for k in 0..treads {
                let tread = base + (k + 1) as f32 * riser;
                for part in [0.25, 0.75] {
                    let x = going * (k as f32 + part);
                    self.baluster(from + d * x, (tread, nose(x) + h - under), d);
                }
            }
        } else {
            // Posts on the treads between, no more than a bay apart, and
            // the infill from post to post.
            // Each in the middle of its tread, so its foot stands on it.
            let n = ((b - a) / kit.bay).ceil().max(1.0) as u32;
            let step = |x: f32| (x / going).floor().clamp(0.0, treads as f32 - 1.0);
            let mut stations: Vec<f32> =
                (0..=n).map(|k| a + (b - a) * k as f32 / n as f32).collect();
            let last = stations.len() - 1;
            for station in &mut stations[1..last] {
                let tread = step(*station);
                *station = going * (tread + 0.5);
                let rail = nose(*station) + h;
                self.post_to(
                    from + d * *station,
                    base + riser * (tread + 1.0),
                    (rail, rail),
                );
            }
            stations.dedup_by(|x, y| (*x - *y).abs() < 0.01);
            for w in stations.windows(2) {
                let (x0, x1) = (w[0], w[1]);
                self.infill(
                    (lift(x0, nose(x0) + h), lift(x1, nose(x1) + h)),
                    (nose(x0), nose(x1)),
                    slope,
                );
            }
        }
        self.rail(lift(a, nose(a) + h), lift(b, nose(b) + h));
    }

    /// The style's lines or panel in one bay, from the post at the
    /// rail's top `tops.0` to the one at `tops.1`, over a floor at
    /// `floors` under each (the steps' front edges on a flight); `slope`
    /// is how much deeper upright than square a rail along it is.
    fn infill(&mut self, tops: (Vec3, Vec3), floors: (f32, f32), slope: f32) {
        let kit = self.kit();
        let depth = kit.top.depth * slope;
        let down = |p: Vec3, by: f32| p - Vec3::Y * by;
        // Room between the rail's underside and the floor, at its least.
        let room = (tops.0.y - floors.0).min(tops.1.y - floors.1) - depth;
        match kit.infill {
            styles::Infill::Cables { gap, .. } => {
                // Evenly from under the rail to the floor, none more than
                // `gap` apart.
                let n = (room / gap).ceil() as u32;
                for j in 1..n {
                    let by = depth + room * j as f32 / n as f32;
                    let line = (down(tops.0, by), down(tops.1, by));
                    if line.0.distance(line.1) > 0.01 {
                        self.cables.push(line);
                    }
                }
            }
            styles::Infill::MidRail => {
                // Its middle halfway between the top rail's and the floor.
                let middle = |top: Vec3, floor: f32| {
                    Vec3::new(top.x, (top.y - styles::PIPE + floor) / 2.0, top.z)
                };
                let line = (middle(tops.0, floors.0), middle(tops.1, floors.1));
                if line.0.distance(line.1) > 0.01 && room > 0.3 {
                    self.cables.push(line);
                }
            }
            styles::Infill::Glass { thick } => {
                let Look::Part { .. } = self.look else {
                    return;
                };
                let flat = Vec2::new(tops.1.x - tops.0.x, tops.1.z - tops.0.z);
                let length = flat.length();
                let clear = kit.post_half + 25.0 / 350.0;
                if length < clear * 2.0 + 0.1 {
                    return;
                }
                let t = clear / length;
                let (a, b) = (tops.0.lerp(tops.1, t), tops.0.lerp(tops.1, 1.0 - t));
                let floor = |t: f32| floors.0 + (floors.1 - floors.0) * t;
                // From over the bottom rail (or 76 mm off the floor) to
                // 25 mm under the top rail.
                let low = kit
                    .bottom
                    .map_or(76.0 / 350.0, |(rail, gap)| gap + rail.depth * slope)
                    + 10.0 / 350.0;
                let high = depth + 25.0 / 350.0;
                let corners = [
                    Vec3::new(a.x, floor(t) + low, a.z),
                    Vec3::new(b.x, floor(1.0 - t) + low, b.z),
                    down(b, high),
                    down(a, high),
                ];
                if corners[3].y - corners[0].y < 0.1 {
                    return;
                }
                let look = styles::finished(self.look, kit.fill);
                self.out
                    .extend(parts::panel("Glass", corners, thick, &look));
            }
            _ => {}
        }
    }

    /// A level rail from `a` to `b` over a floor at `floor`.
    pub fn level(&mut self, a: Vec2, b: Vec2, floor: f32) {
        self.sloped(a, b, (floor, floor));
    }

    /// A rail from `a` to `b` (posts' middles) over a floor rising evenly
    /// from `floors.0` at `a` to `floors.1` at `b`.
    pub fn sloped(&mut self, a: Vec2, b: Vec2, floors: (f32, f32)) {
        self.run(a, b, floors, (true, true));
    }

    /// A rail from `a` to `b` over a floor rising evenly from `floors.0`
    /// to `floors.1`, with a post at each end that `posts` says (else it
    /// bends on into the next stretch there): posts between where it's
    /// longer than the style's bay, a bottom rail off the floor (held up
    /// by a block in the middle of a long wood run), and the infill
    /// between, balusters evenly spaced from one post's face to the
    /// other's, at most `spacing` apart.
    fn run(&mut self, a: Vec2, b: Vec2, floors: (f32, f32), posts: (bool, bool)) {
        let length = a.distance(b);
        if length < 0.05 {
            return;
        }
        let kit = self.kit();
        let floor = |t: f32| floors.0 + (floors.1 - floors.0) * t;
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        // A rail square to the slope is deeper upright.
        let slope = ((floors.1 - floors.0).hypot(length) / length).max(1.0);
        let n = (length / kit.bay).ceil().max(1.0) as u32;
        let at = |k: u32| k as f32 / n as f32;
        for k in 1..n {
            self.post(a.lerp(b, at(k)), floor(at(k)));
        }
        for k in 0..n {
            let (t0, t1) = (at(k), at(k + 1));
            let (p, q) = (a.lerp(b, t0), a.lerp(b, t1));
            let ends = (k > 0 || posts.0, k + 1 < n || posts.1);
            if kit.infill.upright() {
                self.balusters(p, q, (floor(t0), floor(t1)), ends, slope);
            } else {
                let h = self.height;
                self.infill(
                    (lift(p, floor(t0) + h), lift(q, floor(t1) + h)),
                    (floor(t0), floor(t1)),
                    slope,
                );
            }
        }
        self.rail(
            lift(a, floors.0 + self.height),
            lift(b, floors.1 + self.height),
        );
        let Some((rail, gap)) = kit.bottom else {
            return;
        };
        if self.height - kit.top.depth - gap - rail.depth < 0.3 {
            return;
        }
        self.bottom(lift(a, floors.0 + gap), lift(b, floors.1 + gap));
        if !kit.supports {
            return;
        }
        // A block under the middle of each stretch longer than SUPPORTED
        // between posts, so the rail doesn't sag.
        let bay = length / n as f32;
        let blocks = ((bay - POST) / parts::SUPPORTED).floor() as u32;
        let d = (b - a) / length;
        for k in 0..n {
            for j in 1..=blocks {
                let x = bay * (k as f32 + j as f32 / (blocks + 1) as f32);
                let t = x / length;
                let at = a + d * x;
                self.out.push(Block {
                    name: "RailSupport",
                    center: Vec3::new(at.x, floor(t) + gap / 2.0, at.y),
                    rotation: turn(d),
                    size: Vec3::new(rail.size.0, gap + 0.01, rail.size.0 * 0.8),
                    look: self.look.clone(),
                });
            }
        }
    }

    /// Balusters (or pickets) upright between the rails from `a` to `b`,
    /// evenly spaced from one end to the other (from a post's face where
    /// `posts` says there's one).
    fn balusters(&mut self, a: Vec2, b: Vec2, floors: (f32, f32), posts: (bool, bool), slope: f32) {
        let kit = self.kit();
        let length = a.distance(b);
        let d = (b - a) / length;
        let floor = |t: f32| floors.0 + (floors.1 - floors.0) * t;
        let (styles::Infill::Square(across)
        | styles::Infill::Turned(across)
        | styles::Infill::Pickets(across)) = kit.infill
        else {
            return;
        };
        let half = kit.post_half;
        let (from, to) = if length > half * 4.0 {
            (
                if posts.0 { half } else { 0.0 },
                length - if posts.1 { half } else { 0.0 },
            )
        } else {
            (0.0, length)
        };
        let span = to - from;
        let most = self.most_apart(across);
        let n = ((span - most + across) / most).ceil().max(0.0) as u32;
        let gap = (span - n as f32 * across) / (n + 1) as f32;
        let bottom = match kit.bottom {
            Some((rail, gap)) => gap + rail.depth * slope - parts::INTO_RAIL,
            None => parts::BOTTOM_GAP,
        };
        let top = self.height - kit.top.depth * slope + parts::INTO_RAIL;
        for k in 0..n {
            let x = from + gap * (k + 1) as f32 + across * (k as f32 + 0.5);
            let t = x / length;
            self.baluster(a + d * x, (floor(t) + bottom, floor(t) + top), d);
        }
    }

    /// A railing along `path` (points on the plan with the height of the
    /// floor under each in Y): a post at each end and where it turns on
    /// the plan, and it bends without one where only its slope changes.
    pub fn along(&mut self, path: &[Vec3]) {
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        let mut path: Vec<Vec3> = path.to_vec();
        path.dedup_by(|b, a| flat(*a).distance(flat(*b)) < 0.01);
        if path.len() < 2 {
            return;
        }
        // Where a post stands: each end, and each point where it turns
        // more than a few degrees on the plan.
        let turns = |i: usize| {
            if i == 0 || i == path.len() - 1 {
                return true;
            }
            let (u, v) = (
                (flat(path[i]) - flat(path[i - 1])).normalize_or_zero(),
                (flat(path[i + 1]) - flat(path[i])).normalize_or_zero(),
            );
            u.dot(v) < 0.995
        };
        for (i, p) in path.iter().enumerate() {
            if turns(i) {
                self.post(flat(*p), p.y);
            }
        }
        for i in 0..path.len() - 1 {
            let (p, q) = (path[i], path[i + 1]);
            self.run(flat(p), flat(q), (p.y, q.y), (turns(i), turns(i + 1)));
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
        let pieces: Option<Vec<Block>> = sweeps::straight_pieces(&path, false, &sweeps::open())
            .iter()
            .map(|(piece, how)| sweeps::swept("Handrail", &rail, piece, how, self.look))
            .collect();
        match pieces {
            Some(pieces) => self.out.extend(pieces.into_iter().map(along_grain)),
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
            let at = Vec2::new(at.x, at.z);
            let along = self.lines.iter().find_map(|&(a, b)| {
                let (a2, b2) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                let near = a2.distance(at) < POST || b2.distance(at) < POST;
                near.then(|| (b2 - a2).try_normalize()).flatten()
            });
            if let (Some(along), Some(post)) = (along, self.out.get_mut(index)) {
                post.rotation = turn(along);
            }
        }
        let kit = self.kit();
        let frame = styles::finished(self.look, kit.frame);
        let fill = styles::finished(self.look, kit.fill);
        let cable = match kit.infill {
            styles::Infill::Cables { thick, .. } => thick / 2.0,
            _ => styles::PIPE,
        };
        let cable_profile = styles::circle(cable, 0.0);
        let mut rails = vec![(
            "Handrail",
            (kit.top.profile)(),
            &self.lines,
            kit.top.size,
            2,
            &frame,
        )];
        if let Some((rail, _)) = kit.bottom {
            rails.push((
                "BottomRail",
                (rail.profile)(),
                &self.bottoms,
                rail.size,
                3,
                &frame,
            ));
        }
        let name = if kit.infill == styles::Infill::MidRail {
            "MidRail"
        } else {
            "Cable"
        };
        let look = if name == "MidRail" { &frame } else { &fill };
        rails.push((
            name,
            cable_profile,
            &self.cables,
            (cable * 2.0, cable * 2.0),
            4,
            look,
        ));
        let mut made = Vec::new();
        for (name, profile, lines, (across, up), k, look) in rails {
            for (path, closed) in sweeps::runs(lines) {
                let how = Sweep {
                    closed,
                    ..sweeps::open()
                };
                let first = path.first().map_or(Vec2::ZERO, |p| Vec2::new(p.x, p.z));
                let mut look = look.clone();
                if let Look::Part { color, .. } = &mut look {
                    *color = parts::tone(*color, first, k);
                }
                // In pieces straight on the plan, mitred where they meet,
                // so each collides as the rail it is (`sweeps::STRAY`).
                let pieces: Option<Vec<Block>> = sweeps::straight_pieces(&path, closed, &how)
                    .iter()
                    .map(|(piece, how)| sweeps::swept(name, &profile, piece, how, &look))
                    .collect();
                match pieces {
                    Some(pieces) => made.extend(pieces.into_iter().map(along_grain)),
                    // Not a plain part's look, or it can't be swept: a box
                    // along each stretch, under its line (the top rail),
                    // over it (the bottom one) or round it.
                    None => {
                        let mut stretches: Vec<(Vec3, Vec3)> =
                            path.windows(2).map(|w| (w[0], w[1])).collect();
                        if closed && let (Some(&a), Some(&b)) = (path.last(), path.first()) {
                            stretches.push((a, b));
                        }
                        let lift = match name {
                            "Handrail" => -up / 2.0,
                            "BottomRail" => up / 2.0,
                            _ => 0.0,
                        };
                        let lift = Vec3::new(0.0, lift, 0.0);
                        for (a, b) in stretches {
                            made.extend(beam(name, a + lift, b + lift, (across, up), &look));
                        }
                    }
                }
            }
        }
        self.out.append(&mut made);
        // What a character walks into: an unseen wall under each stretch
        // of handrail, from the floor to the rail. Its wall rays pass
        // between balusters and over a bottom rail it steps up onto, so
        // without one it walked through a railing.
        let unseen = part(Material::SmoothPlastic, Color3::new(1.0, 1.0, 1.0), 1.0);
        let down = Vec3::new(0.0, self.height / 2.0, 0.0);
        for &(a, b) in &self.lines {
            self.out.extend(beam(
                "RailGuard",
                a - down,
                b - down,
                (GUARD, self.height),
                &unseen,
            ));
        }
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
    pub style: Style,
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
    rails.style = railing.style;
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

/// How a railing made by [`railing_along`] looks: a PlanRailing's
/// settings, or a PlanStair's or PlanRamp's `RailingStyle`,
/// `RailingHeight`, `Material`, `MaterialVariant` and `Color`.
#[derive(Clone, Debug, PartialEq)]
pub struct RailingLook {
    pub style: Style,
    /// Its rail's top above the floor.
    pub height: f32,
    /// The most units between balusters' middles.
    pub spacing: f32,
    pub material: Material,
    pub variant: Option<String>,
    pub color: Color3,
}

impl RailingLook {
    /// A Porch railing `height` tall, in `material` and `color`.
    pub fn new(height: f32, material: Material, color: Color3) -> Self {
        Self {
            style: Style::Porch,
            height,
            spacing: SPACING,
            material,
            variant: None,
            color,
        }
    }
}

/// A railing along `path` (its points on the plan, each with the height
/// of the floor under it in Y), as `look` says: a post at each end and
/// wherever it turns on the plan (and between, no more than the style's
/// bay apart); where only its slope changes (a ramp meeting a landing) it
/// bends on without one. Stand `path` [`INSET`] in from the edge of what
/// it guards, so its posts' feet stand wholly on it. A path can come back
/// over a spot higher up (a ramp that turns back above itself): posts
/// are shared only at the same spot and height.
pub fn railing_along(path: &[Vec3], look: &RailingLook) -> Vec<Block> {
    let part = part(look.material, look.color, 0.0).with_variant(look.variant.as_deref());
    let mut out = Vec::new();
    let mut rails = Rails::new(&mut out, &part, look.height);
    rails.spacing = look.spacing;
    rails.style = look.style;
    rails.along(path);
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
        let depth = rails.kit().top.depth;
        rails.baluster(at, (top, top + h - depth + parts::INTO_RAIL), facing);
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
