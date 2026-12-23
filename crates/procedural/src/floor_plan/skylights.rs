//! Skylights (world building, building list item 7): a **PlanSkylight**
//! sits in the slope of a gable or hip PlanRoof over its `Point` on the
//! plan, `Width` along the slope's eave and `Length` up it. The roof
//! leaves a hole for it (`roofs::roof_blocks` cuts the slope's triangles
//! round it on the plan), and it makes a curb round the hole standing up
//! off the slope and a pane of glass over it, in the slope's plane.
//!
//! Its slope is the one whose face is under its `Point`; it lines up with
//! that slope's eave. A point over no slope (a flat or shed roof, a gable
//! end, past the eaves) places nothing.

use super::roofs::{Pitched, Roof, RoofShape, pitched};
use super::*;

/// How tall a skylight's curb stands off the slope, and how wide it is.
const CURB: (f32, f32) = (0.35, 0.25);
/// How thick its glass is.
const PANE: f32 = 0.06;

/// One PlanSkylight, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Skylight {
    pub id: InstanceId,
    pub at: Vec2,
    /// Along the eave, and up the slope (along the slope itself).
    pub width: f32,
    pub length: f32,
    pub glass: GlassKind,
    /// Its curb's colour.
    pub color: Color3,
}

/// Where a skylight sits on a roof: the slope's edge, the hole it leaves
/// (anticlockwise on the plan), the slope's eave line's start and its
/// direction along and in.
pub(super) struct Placed {
    pub edge: usize,
    pub hole: [Vec2; 4],
    pub eave: Vec2,
    pub along: Vec2,
    pub inward: Vec2,
}

/// Whether `p` is in the triangle `t` (either way round).
fn inside(t: [Vec2; 3], p: Vec2) -> bool {
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
    let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
    s.iter().all(|&x| x >= -1e-4) || s.iter().all(|&x| x <= 1e-4)
}

/// The slope of `roof` (its slopes `pitched`) whose face is under `at`
/// on the plan, if any: a gable or hip roof's, not a gable end.
pub(super) fn slope_under(pitched: &Pitched, roof: &Roof, at: Vec2) -> Option<Slot> {
    if !matches!(roof.shape, RoofShape::Gable | RoofShape::Hip) {
        return None;
    }
    let Pitched { outer, ends, faces } = pitched;
    let n = outer.len();
    let &(_, edge) = faces
        .iter()
        .find(|(corners, edge)| !ends[*edge] && inside(corners.map(|(p, _)| p), at))?;
    let (a, b) = (outer[edge], outer[(edge + 1) % n]);
    let along = (b - a).try_normalize()?;
    // Anticlockwise, in is each edge's left.
    Some(Slot {
        edge,
        eave: a,
        along,
        inward: along.perp(),
    })
}

/// A slope something sits in: its edge, its eave line's start, and its
/// directions along the eave and in (up the slope) on the plan.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slot {
    pub edge: usize,
    pub eave: Vec2,
    pub along: Vec2,
    pub inward: Vec2,
}

/// The first of `plan`'s roofs and outlines where `find` gives something:
/// with the roof, where its slopes start and its slopes over the outline.
pub(super) fn on_roofs<'a, T>(
    plan: &'a Plan,
    layout: &Layout,
    find: impl Fn(&'a Roof, f32, &Pitched) -> Option<T>,
) -> Option<T> {
    let half = plan.settings.wall_thickness / 2.0;
    plan.roofs.iter().find_map(|roof| {
        let outlines = layout.roof_outlines(plan, roof);
        let top = roofs::roof_base(plan, &outlines, roof);
        outlines.iter().find_map(|outline| {
            let outline = roofs::straightened(outline);
            if outline.len() < 3 {
                return None;
            }
            find(roof, top, &pitched(&outline, roof, half))
        })
    })
}

impl Skylight {
    /// Where it sits on `roof`'s slopes `pitched`, if it's over one.
    pub(super) fn place(&self, pitched: &Pitched, roof: &Roof) -> Option<Placed> {
        let Slot {
            edge,
            eave,
            along,
            inward,
        } = slope_under(pitched, roof, self.at)?;
        // Seen from above, its length up the slope is shorter.
        let (w, l) = (self.width / 2.0, self.length * roof.pitch.cos() / 2.0);
        let c = self.at;
        Some(Placed {
            edge,
            hole: [
                c - along * w - inward * l,
                c + along * w - inward * l,
                c + along * w + inward * l,
                c - along * w + inward * l,
            ],
            eave,
            along,
            inward,
        })
    }
}

/// Where `skylight` sits: on the first gable or hip roof of `plan` it's
/// over, and where that roof's slopes start.
fn placed<'a>(
    plan: &'a Plan,
    layout: &Layout,
    skylight: &Skylight,
) -> Option<(&'a Roof, f32, Placed)> {
    on_roofs(plan, layout, |roof, top, pitched| {
        Some((roof, top, skylight.place(pitched, roof)?))
    })
}

/// The hole `skylight` leaves in its roof, seen from above on the plan,
/// if it's over a slope.
pub fn skylight_hole(plan: &Plan, layout: &Layout, skylight: &Skylight) -> Option<[Vec2; 4]> {
    placed(plan, layout, skylight).map(|(_, _, placed)| placed.hole)
}

/// The curb and glass of `skylight`, on the first gable or hip roof of
/// `plan` it sits on.
pub fn skylight_blocks(plan: &Plan, layout: &Layout, skylight: &Skylight) -> Vec<Block> {
    match placed(plan, layout, skylight) {
        Some((roof, top, placed)) => blocks(skylight, roof, top, &placed),
        None => Vec::new(),
    }
}

/// The pieces of `skylight` sitting at `placed` on `roof`, whose slopes
/// start at `top`.
fn blocks(skylight: &Skylight, roof: &Roof, top: f32, placed: &Placed) -> Vec<Block> {
    let rise = roof.pitch.tan();
    let thickness = roof.thickness.max(0.05);
    // The slope's top surface `inwards` in from its eave line.
    let surface = |p: Vec2| {
        let inwards = (p - placed.eave).dot(placed.inward);
        Vec3::new(
            p.x,
            top + inwards * rise + thickness / roof.pitch.cos(),
            p.y,
        )
    };
    // Up off the slope, square to it.
    let along = Vec3::new(placed.along.x, 0.0, placed.along.y);
    let up_slope = Vec3::new(placed.inward.x, rise, placed.inward.y).normalize();
    let normal = up_slope.cross(along).normalize();
    let normal = if normal.y < 0.0 { -normal } else { normal };
    let curb = part(Material::SmoothPlastic, skylight.color, 0.0);
    let (curb_up, curb_width) = CURB;
    let off = |p: Vec2, by: f32| surface(p) + normal * by;
    let hole = placed.hole;
    let middle = hole.iter().copied().sum::<Vec2>() / 4.0;
    let mut out = Vec::new();
    // The curb's four sides, round the hole's edges, standing up from
    // just under the surface (so no gap shows).
    for i in 0..4 {
        let (a, b) = (hole[i], hole[(i + 1) % 4]);
        let raise = (curb_up - thickness) / 2.0;
        let (pa, pb) = (off(a, raise), off(b, raise));
        let d = (pb - pa).normalize_or_zero();
        // Out past the corners by its width, so the sides close round.
        let (pa, pb) = (pa - d * curb_width, pb + d * curb_width);
        // Its width outside the hole: away from the hole's middle, along
        // the slope.
        let across = normal.cross(d).normalize_or_zero();
        let away = (pa + pb) / 2.0 - off(middle, raise);
        let out_by = across * away.dot(across).signum() * (curb_width / 2.0);
        let center = (pa + pb) / 2.0 + out_by;
        out.push(Block {
            name: "SkylightCurb",
            center,
            rotation: Quat::from_mat3(&glam::Mat3::from_cols(d, normal, d.cross(normal))),
            size: Vec3::new(pa.distance(pb), curb_up + thickness, curb_width),
            look: curb.clone(),
        });
    }
    // The glass over the hole, on top of the curb.
    let (material, color, transparency) = skylight.glass.look();
    out.push(Block {
        name: "Glass",
        center: off(middle, curb_up - PANE / 2.0),
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(along, normal, along.cross(normal))),
        size: Vec3::new(skylight.width, PANE, skylight.length),
        look: part(material, color, transparency),
    });
    out
}
