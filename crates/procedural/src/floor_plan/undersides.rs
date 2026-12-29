//! What's under a staircase's flights and landings, and under a ramp
//! (Paul's 2026-12-25 ask: "the bottom can optionally be solid, have
//! support structure, or have nothing, or place my own support
//! structures"). One choice, `Underside` (`PlanUnderside`), shared by
//! PlanStair and PlanRamp:
//!
//! - **Solid**: filled in down to the ground, as masonry steps or a
//!   boxed-in stair with a closet under it.
//! - **Supports**: posts (or columns, or piers) standing on the ground
//!   under both edges, with a beam across under them, as many as the
//!   span needs; landings get one at each corner.
//! - **Open**: nothing under it. It spans on its own sides from the floor
//!   to the landing or floor above, so what shows from below is its own
//!   underside (a stair style gives it a soffit, a waist slab or its
//!   stringers).
//! - **Custom**: as Open, for the user's own PlanColumns and PlanBeams. A
//!   column with no height of its own stands up under whatever is over it
//!   ([`first_above`]).
//!
//! What the supports are like comes from a [`Kit`]: timber posts, steel
//! columns on base plates, concrete piers or slim steel posts, each
//! with its own beam across.

use super::*;

/// What's under stairs or a ramp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Underside {
    #[default]
    Solid,
    Supports,
    Open,
    Custom,
}

impl Underside {
    pub const ALL: [Underside; 4] = [
        Underside::Solid,
        Underside::Supports,
        Underside::Open,
        Underside::Custom,
    ];

    /// Its name, as `PlanUnderside` has it.
    pub fn name(self) -> &'static str {
        match self {
            Underside::Solid => "Solid",
            Underside::Supports => "Supports",
            Underside::Open => "Open",
            Underside::Custom => "Custom",
        }
    }

    /// Its name on a button.
    pub fn label(self) -> &'static str {
        match self {
            Underside::Solid => "Solid",
            Underside::Supports => "Supports",
            Underside::Open => "Open",
            Underside::Custom => "Add your own",
        }
    }

    /// What it does, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Underside::Solid => {
                "Filled in down to the ground, like masonry steps or a stair boxed in with a closet under it."
            }
            Underside::Supports => {
                "Posts or columns under both sides, reaching the ground, with a beam across them, as often as the span needs. Landings get one at each corner."
            }
            Underside::Open => {
                "Nothing underneath: it spans on its own sides from the floor to the floor above, and you can walk under it."
            }
            Underside::Custom => {
                "Nothing underneath, so you can place your own posts and beams with the Column and Beam tools. A column with no height of its own reaches up to the underside."
            }
        }
    }

    pub fn of(value: Option<&Value>) -> Underside {
        match value {
            Some(Value::EnumItem(item)) => Underside::ALL
                .into_iter()
                .find(|u| u.name() == item.item)
                .unwrap_or_default(),
            _ => Underside::Solid,
        }
    }
}

/// What a support is made like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportKind {
    /// Square wood posts (6x6) under a doubled 2x8 beam.
    Timber,
    /// Square steel tube columns (4x4) on base plates, under a steel
    /// channel.
    Steel,
    /// Concrete piers a foot square, straight up under it.
    Concrete,
    /// Slim steel posts (3x3) on base plates, one under the middle.
    Slim,
}

impl SupportKind {
    /// Units across a post.
    pub fn post(self) -> f32 {
        match self {
            SupportKind::Timber => 0.4,
            SupportKind::Steel => 0.29,
            SupportKind::Concrete => 0.87,
            SupportKind::Slim => 0.2,
        }
    }

    /// Units wide and deep: the beam across under a pair of posts, if it
    /// has one.
    fn beam(self) -> Option<(f32, f32)> {
        match self {
            SupportKind::Timber => Some((0.22, 0.53)),
            SupportKind::Steel => Some((0.19, 0.44)),
            SupportKind::Concrete | SupportKind::Slim => None,
        }
    }

    /// Units across and thick: the plate a post stands on, if any.
    fn plate(self) -> Option<(f32, f32)> {
        match self {
            SupportKind::Steel => Some((0.73, 0.05)),
            SupportKind::Slim => Some((0.5, 0.04)),
            SupportKind::Timber | SupportKind::Concrete => None,
        }
    }

    /// The most units on the plan between supports along a span.
    fn span(self) -> f32 {
        match self {
            // 6 feet for wood, 10 for steel and concrete.
            SupportKind::Timber => 5.2,
            SupportKind::Steel | SupportKind::Concrete => 8.7,
            SupportKind::Slim => 7.0,
        }
    }
}

/// How supports look: their kind, their look, and whether there's one
/// down the middle (a single spine) instead of one under each side.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    pub kind: SupportKind,
    pub look: Look,
    pub middle: bool,
}

/// A flight's or ramp stretch's line on the plan, `width` wide, its
/// underside `under.0` up at `from` and `under.1` at `to`, over ground at
/// `ground`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: Vec2,
    pub to: Vec2,
    pub width: f32,
    pub under: (f32, f32),
    pub ground: f32,
}

impl Span {
    fn length(&self) -> f32 {
        self.from.distance(self.to)
    }

    /// Its underside `x` units along from `from`.
    fn under_at(&self, x: f32) -> f32 {
        let t = (x / self.length().max(1e-4)).clamp(0.0, 1.0);
        self.under.0 + (self.under.1 - self.under.0) * t
    }
}

/// Units a support's foot must be under something for it to stand
/// there: lower down, the flight rests on the floor as it is.
const LOWEST_SUPPORT: f32 = 1.0;

/// What goes under `span` for `underside`.
pub fn under(out: &mut Vec<Block>, span: &Span, underside: Underside, kit: &Kit) {
    match underside {
        Underside::Solid => out.extend(fill(span, &kit.look)),
        Underside::Supports => supports(out, span, kit),
        Underside::Open | Underside::Custom => {}
    }
}

/// A box from the ground up to the lower end of `span`'s underside and a
/// wedge over it up to the higher end: everything under it filled in.
pub fn fill(span: &Span, look: &Look) -> Vec<Block> {
    let length = span.length();
    let Some(d) = (span.to - span.from).try_normalize() else {
        return Vec::new();
    };
    let (low, high) = (
        span.under.0.min(span.under.1),
        span.under.0.max(span.under.1),
    );
    let middle = (span.from + span.to) / 2.0;
    let mut out = Vec::new();
    if low - span.ground > 0.01 {
        out.push(Block {
            name: "Infill",
            center: Vec3::new(middle.x, (span.ground + low) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(length, low - span.ground, span.width),
            look: look.clone(),
        });
    }
    if high - low > 0.01 {
        // A wedge is tall at its +Z end: the higher end.
        let up = if span.under.1 >= span.under.0 { d } else { -d };
        let along = Vec3::new(up.x, 0.0, up.y);
        out.push(Block {
            name: "Infill",
            center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
            rotation: Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Y.cross(along), Vec3::Y, along)),
            size: Vec3::new(span.width, high - low, length),
            look: look.as_wedge(),
        });
    }
    out
}

/// Posts under both edges of `span` (one under the middle for a spine)
/// at most the kit's span apart, each pair under a beam across, where
/// they'd be at least [`LOWEST_SUPPORT`] tall.
pub fn supports(out: &mut Vec<Block>, span: &Span, kit: &Kit) {
    let length = span.length();
    let Some(d) = (span.to - span.from).try_normalize() else {
        return;
    };
    let gaps = (length / kit.kind.span()).ceil().max(2.0) as usize;
    for k in 1..gaps {
        let x = length * k as f32 / gaps as f32;
        let top = span.under_at(x);
        if top - span.ground < LOWEST_SUPPORT {
            continue;
        }
        let at = span.from + d * x;
        post_pair(out, at, d, span.width, (span.ground, top), kit);
    }
}

/// Posts at the corners of a landing over `outline` whose underside is
/// at `bottom`, for `underside`, or the landing filled down to the
/// ground.
pub fn landing(
    out: &mut Vec<Block>,
    outline: &[Vec2],
    (ground, bottom): (f32, f32),
    underside: Underside,
    kit: &Kit,
) {
    if bottom - ground < 0.01 {
        return;
    }
    match underside {
        Underside::Solid => out.extend(slab_blocks(
            "Infill",
            outline,
            ground,
            bottom - ground,
            is_rectangle(outline),
            &kit.look,
        )),
        Underside::Supports => {
            let middle = outline.iter().copied().sum::<Vec2>() / outline.len().max(1) as f32;
            let w = kit.kind.post();
            for &corner in outline {
                let toward = (middle - corner).normalize_or_zero();
                let at = corner + toward * w * 0.75;
                post(out, at, (ground, bottom), kit);
            }
        }
        Underside::Open | Underside::Custom => {}
    }
}

/// A post standing on `ground` up to `top` at `at`, on its plate.
fn post(out: &mut Vec<Block>, at: Vec2, (ground, top): (f32, f32), kit: &Kit) {
    let w = kit.kind.post();
    let mut foot = ground;
    if let Some((across, thick)) = kit.kind.plate() {
        out.push(Block {
            name: "BasePlate",
            center: Vec3::new(at.x, ground + thick / 2.0, at.y),
            rotation: Quat::IDENTITY,
            size: Vec3::new(across, thick, across),
            look: kit.look.clone(),
        });
        foot += thick;
    }
    if top - foot > 0.01 {
        out.push(Block {
            name: "Support",
            center: Vec3::new(at.x, (foot + top) / 2.0, at.y),
            rotation: Quat::IDENTITY,
            size: Vec3::new(w, top - foot, w),
            look: kit.look.clone(),
        });
    }
}

/// A beam across under a span going `d` at `at` with its top at `top`,
/// and posts under it at each edge (or one in the middle).
fn post_pair(
    out: &mut Vec<Block>,
    at: Vec2,
    d: Vec2,
    width: f32,
    (ground, top): (f32, f32),
    kit: &Kit,
) {
    let w = kit.kind.post();
    let across = d.perp();
    let mut post_top = top;
    if let Some((beam_wide, beam_deep)) = kit.kind.beam()
        && !kit.middle
    {
        out.push(Block {
            name: "SupportBeam",
            center: Vec3::new(at.x, top - beam_deep / 2.0, at.y),
            rotation: turn(across),
            size: Vec3::new(width, beam_deep, beam_wide),
            look: kit.look.clone(),
        });
        post_top = top - beam_deep;
    }
    if kit.middle {
        post(out, at, (ground, post_top), kit);
        return;
    }
    let inset = width / 2.0 - w / 2.0;
    for side in [-1.0, 1.0] {
        post(out, at + across * side * inset, (ground, post_top), kit);
    }
}

/// A sloped slab `thickness` deep (square to its slope), `width` wide,
/// its top face through `a` and `b` (their heights in Y): the underside
/// of an open ramp, or a concrete stair's waist.
pub fn slab(
    name: &'static str,
    a: Vec3,
    b: Vec3,
    width: f32,
    thickness: f32,
    look: &Look,
) -> Option<Block> {
    let flat = Vec2::new(b.x - a.x, b.z - a.z);
    let d = flat.try_normalize()?;
    let pitch = (b.y - a.y).atan2(flat.length());
    let rotation = turn(d) * Quat::from_rotation_z(pitch);
    // Down from the top face's middle, square to the slope.
    let down = rotation * Vec3::new(0.0, -thickness / 2.0, 0.0);
    Some(Block {
        name,
        center: (a + b) / 2.0 + down,
        rotation,
        size: Vec3::new((b - a).length(), thickness, width),
        look: look.clone(),
    })
}

/// How far up from `foot` the first of `blocks` is, straight above it:
/// where a support standing there reaches up to. See-through blocks
/// (an unseen walking ramp) don't count.
pub fn first_above(blocks: &[Block], foot: Vec3) -> Option<f32> {
    blocks
        .iter()
        .filter(|block| !unseen(block))
        .filter_map(|block| up_into(block, foot))
        .filter(|&up| up > 0.05)
        .min_by(f32::total_cmp)
}

/// How high the underside of `plan`'s stairs and ramps is over `at`,
/// above `base`, anywhere within `reach` of it (`f32::MAX` if none is
/// over it): where a support placed by hand under them, `reach` from its
/// middle to its side, reaches up to. Seen across its top, so it stops
/// under bar grating, not between the bars.
pub fn over(plan: &Plan, at: Vec2, base: f32, reach: f32) -> f32 {
    let inside = |outline: &[Vec2]| super::inside(outline, at);
    let stairs = plan
        .stairs
        .iter()
        .filter(|stair| stair.outlines().iter().any(|o| inside(o)))
        .flat_map(super::stairs::stair_blocks);
    let ramps = plan
        .ramps
        .iter()
        .filter(|ramp| inside(&ramp.outline()))
        .flat_map(|ramp| super::ramps::ramp_blocks(plan, ramp));
    let blocks: Vec<Block> = stairs.chain(ramps).collect();
    if blocks.is_empty() {
        return f32::MAX;
    }
    first_within(&blocks, Vec3::new(at.x, base, at.y), reach).map_or(f32::MAX, |up| base + up)
}

/// [`first_above`] for something `reach` from its middle to its side:
/// the first block any of it would meet going straight up.
fn first_within(blocks: &[Block], foot: Vec3, reach: f32) -> Option<f32> {
    blocks
        .iter()
        .filter(|block| !unseen(block))
        .filter_map(|block| {
            if let Look::Swept(_) = block.look {
                let mut lowest: Option<f32> = None;
                for i in -2..=2 {
                    for j in -2..=2 {
                        let p = foot + Vec3::new(i as f32, 0.0, j as f32) * reach * 0.45;
                        if let Some(up) = up_into(block, p).filter(|&up| up > 0.05) {
                            lowest = Some(lowest.map_or(up, |l: f32| l.min(up)));
                        }
                    }
                }
                return lowest;
            }
            // Its box grown by `reach` each way across the plan.
            let mut grown = block.clone();
            grown.size += Vec3::new(reach * 2.0, 0.0, reach * 2.0);
            up_into_box(&grown, foot).filter(|&up| up > 0.05)
        })
        .min_by(f32::total_cmp)
}

fn unseen(block: &Block) -> bool {
    matches!(block.look, Look::Part { transparency, .. } if transparency >= 0.99)
}

/// How far up from `foot` a ray straight up first meets `block`: its
/// triangles for a solid of its own (a sloped stringer's box is far
/// bigger than it), else its box.
fn up_into(block: &Block, foot: Vec3) -> Option<f32> {
    if let Look::Swept(swept) = &block.look {
        let body = &swept.body;
        let at = |i: u32| block.center + block.rotation * Vec3::from(body.positions[i as usize]);
        return body
            .indices
            .chunks_exact(3)
            .filter_map(|t| {
                let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
                // Where the upright line through `foot` crosses the
                // triangle, seen from above.
                let flat = |p: Vec3| Vec2::new(p.x, p.z);
                let (p, a2, b2, c2) = (flat(foot), flat(a), flat(b), flat(c));
                let area = (b2 - a2).perp_dot(c2 - a2);
                if area.abs() < 1e-8 {
                    return None;
                }
                let u = (b2 - p).perp_dot(c2 - p) / area;
                let v = (c2 - p).perp_dot(a2 - p) / area;
                let w = 1.0 - u - v;
                (u >= -1e-5 && v >= -1e-5 && w >= -1e-5)
                    .then_some(a.y * u + b.y * v + c.y * w - foot.y)
            })
            .filter(|&up| up >= 0.0)
            .min_by(f32::total_cmp);
    }
    up_into_box(block, foot)
}

/// How far up from `foot` a ray straight up first meets `block`'s box.
fn up_into_box(block: &Block, foot: Vec3) -> Option<f32> {
    let inverse = block.rotation.inverse();
    let origin = inverse * (foot - block.center);
    let dir = inverse * Vec3::Y;
    let half = block.size / 2.0;
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for axis in 0..3 {
        let (o, v, h) = (origin[axis], dir[axis], half[axis]);
        if v.abs() < 1e-6 {
            if o.abs() > h {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((-h - o) / v, (h - o) / v);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    (near <= far && far > 0.0).then_some(near.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit(kind: SupportKind) -> Kit {
        Kit {
            kind,
            look: part(Material::Wood, Color3::new(0.5, 0.4, 0.3), 0.0),
            middle: false,
        }
    }

    fn span() -> Span {
        Span {
            from: Vec2::ZERO,
            to: Vec2::new(0.0, 12.0),
            width: 4.0,
            under: (0.0, 10.0),
            ground: 0.0,
        }
    }

    #[test]
    fn a_solid_underside_fills_from_the_ground_to_the_slope() {
        let blocks = fill(&span(), &kit(SupportKind::Timber).look);
        assert_eq!(blocks.len(), 1, "the foot is on the ground: one wedge");
        let wedge = &blocks[0];
        assert!(matches!(wedge.look, Look::Part { wedge: true, .. }));
        assert!((wedge.size.y - 10.0).abs() < 1e-4);
        // Something stands over every point under the flight.
        for y in [1.0, 6.0, 11.0] {
            let up = first_above(&blocks, Vec3::new(0.0, -0.5, y));
            assert!(up.is_some(), "nothing over {y}");
        }
    }

    #[test]
    fn supports_reach_the_ground_and_stop_under_the_span() {
        let mut out = Vec::new();
        supports(&mut out, &span(), &kit(SupportKind::Timber));
        let posts: Vec<&Block> = out.iter().filter(|b| b.name == "Support").collect();
        assert!(
            posts.len() >= 2 && posts.len().is_multiple_of(2),
            "{}",
            posts.len()
        );
        for post in &posts {
            let foot = post.center.y - post.size.y / 2.0;
            assert!(foot.abs() < 1e-4, "post foot at {foot}");
        }
        // Each beam's top is the underside where it is.
        for beam in out.iter().filter(|b| b.name == "SupportBeam") {
            let top = beam.center.y + beam.size.y / 2.0;
            let wanted = span().under_at(beam.center.z);
            assert!((top - wanted).abs() < 1e-3, "{top} vs {wanted}");
        }
    }

    #[test]
    fn steel_columns_stand_on_plates_and_a_spine_gets_one_post() {
        let mut out = Vec::new();
        let mut spine = kit(SupportKind::Slim);
        spine.middle = true;
        supports(&mut out, &span(), &spine);
        let posts = out.iter().filter(|b| b.name == "Support").count();
        let plates = out.iter().filter(|b| b.name == "BasePlate").count();
        assert!(posts >= 1);
        assert_eq!(posts, plates);
        for post in out.iter().filter(|b| b.name == "Support") {
            assert!(
                post.center.x.abs() < 1e-4,
                "a spine's post is in the middle"
            );
        }
    }

    #[test]
    fn open_and_custom_leave_nothing_underneath() {
        for underside in [Underside::Open, Underside::Custom] {
            let mut out = Vec::new();
            under(&mut out, &span(), underside, &kit(SupportKind::Steel));
            assert!(out.is_empty());
            let square = vec![
                Vec2::ZERO,
                Vec2::new(4.0, 0.0),
                Vec2::new(4.0, 4.0),
                Vec2::new(0.0, 4.0),
            ];
            landing(
                &mut out,
                &square,
                (0.0, 5.0),
                underside,
                &kit(SupportKind::Steel),
            );
            assert!(out.is_empty());
        }
    }

    #[test]
    fn a_sloped_slab_has_its_top_face_through_both_points() {
        let (a, b) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 6.0, 8.0));
        let block = slab("Waist", a, b, 4.0, 0.5, &kit(SupportKind::Concrete).look).unwrap();
        let up = block.rotation * Vec3::Y;
        let top_middle = block.center + up * 0.25;
        assert!(top_middle.distance((a + b) / 2.0) < 1e-4);
    }

    #[test]
    fn first_above_finds_the_underside_of_a_sloped_slab() {
        let (a, b) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 10.0, 10.0));
        let block = slab("Waist", a, b, 4.0, 0.5, &kit(SupportKind::Concrete).look).unwrap();
        let up = first_above(&[block], Vec3::new(0.0, 0.0, 5.0)).unwrap();
        // Top through y = 5 at z = 5; 0.5 thick square to a 45° slope is
        // 0.71 straight down.
        assert!((up - (5.0 - 0.5 * 2f32.sqrt())).abs() < 1e-3, "{up}");
    }
}
