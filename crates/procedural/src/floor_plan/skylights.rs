//! Skylights (world building, building list item 7): a **PlanSkylight**
//! sits in the slope of a gable or hip PlanRoof over its `Point` on the
//! plan, `Width` along the slope's eave and `Length` up it. The roof
//! leaves a hole for it (`roofs::roof_blocks` cuts the slope's triangles
//! round it on the plan), and it makes a curb round the hole standing up
//! off the slope, a pane of glass over it, in the slope's plane, and a
//! flashing collar round the curb: metal lying on the slope out from each
//! side (widest at the head, up the slope, where water comes down on it)
//! and turned up against the curb.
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
/// Units its flashing reaches out over the slope from the curb's outer
/// faces: at the sill (down the slope), each side, and the head (up it).
const FLASH_OUT: [f32; 3] = [0.35, 0.3, 0.5];
/// Units: how far up the curb's faces the flashing turns, and how thick
/// its metal is.
const FLASH_UP: f32 = 0.15;
const FLASH_SHEET: f32 = 0.02;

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
/// direction along and in, and how much it rises per unit in.
pub(super) struct Placed {
    pub edge: usize,
    pub hole: [Vec2; 4],
    pub eave: Vec2,
    pub along: Vec2,
    pub inward: Vec2,
    pub rise: f32,
}

/// Whether `p` is in the triangle `t` (either way round).
fn inside(t: [Vec2; 3], p: Vec2) -> bool {
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
    let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
    s.iter().all(|&x| x >= -1e-4) || s.iter().all(|&x| x <= 1e-4)
}

impl Skylight {
    /// Where it sits on `roof`'s slopes `pitched`, if it's over one.
    pub(super) fn place(&self, pitched: &Pitched, roof: &Roof) -> Option<Placed> {
        if !matches!(roof.shape, RoofShape::Gable | RoofShape::Hip) {
            return None;
        }
        let Pitched {
            outer,
            ends,
            faces,
            profile,
            ..
        } = pitched;
        let rise = profile.rise_at(0.0);
        let n = outer.len();
        let &(_, edge) = faces
            .iter()
            .find(|(corners, edge)| !ends[*edge] && inside(corners.map(|(p, _)| p), self.at))?;
        let (a, b) = (outer[edge], outer[(edge + 1) % n]);
        let along = (b - a).try_normalize()?;
        // Anticlockwise, in is each edge's left.
        let inward = along.perp();
        // Seen from above, its length up the slope is shorter.
        let (w, l) = (self.width / 2.0, self.length * rise.atan().cos() / 2.0);
        let c = self.at;
        Some(Placed {
            edge,
            hole: [
                c - along * w - inward * l,
                c + along * w - inward * l,
                c + along * w + inward * l,
                c - along * w + inward * l,
            ],
            eave: a,
            along,
            inward,
            rise,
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
    let half = plan.settings.wall_thickness / 2.0;
    plan.roofs.iter().find_map(|roof| {
        let outlines = layout.roof_outlines(plan, roof);
        let top = roofs::roof_base(plan, &outlines, roof);
        outlines.iter().find_map(|outline| {
            let outline = roofs::straightened(outline);
            if outline.len() < 3 {
                return None;
            }
            let placed = skylight.place(&pitched(&outline, roof, half), roof)?;
            Some((roof, top, placed))
        })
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
    let rise = placed.rise;
    let thickness = roof.thickness.max(0.05);
    // The slope's top surface `inwards` in from its eave line.
    let surface = |p: Vec2| {
        let inwards = (p - placed.eave).dot(placed.inward);
        Vec3::new(
            p.x,
            top + inwards * rise + thickness * (1.0 + rise * rise).sqrt(),
            p.y,
        )
    };
    // Up off the slope, square to it.
    let along = Vec3::new(placed.along.x, 0.0, placed.along.y);
    let up_slope = Vec3::new(placed.inward.x, rise, placed.inward.y).normalize();
    let normal = up_slope.cross(along).normalize();
    let normal = if normal.y < 0.0 { -normal } else { normal };
    let curb = part(Material::Plastic, skylight.color, 0.0);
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
    // The flashing collar: on each side a sheet lying on the slope from
    // the curb's outer face out over the roof (its underside just under
    // the slope's top, so it sits on it with no gap), and a sheet turned
    // up against the curb's face. The sill and head (along the eave, sides
    // 0 and 2) run on out past the corners over the ends of the side
    // sheets' reach, so the collar closes round without two sheets lying
    // on each other.
    let metal = super::roof_creases::flashing_look(roof);
    let out_at = |i: usize| match i {
        0 => FLASH_OUT[0],
        2 => FLASH_OUT[2],
        _ => FLASH_OUT[1],
    };
    for i in 0..4 {
        let (a, b) = (hole[i], hole[(i + 1) % 4]);
        let reach = out_at(i);
        // A sheet along this side, on the slope `raised` off it (its
        // middle), from `near` to `far` out from the hole's edge (along
        // the slope, square to the side), running on `past` the hole's
        // corners, `thick` square to the slope.
        let sheet = |raised: f32, near: f32, far: f32, past: f32, thick: f32| {
            let (pa, pb) = (off(a, raised), off(b, raised));
            let d = (pb - pa).normalize_or_zero();
            let across = normal.cross(d).normalize_or_zero();
            let across = if (off(middle, raised) - pa).dot(across) > 0.0 {
                -across
            } else {
                across
            };
            let out_by = across * ((near + far) / 2.0);
            Block {
                name: "SkylightFlashing",
                center: (pa + pb) / 2.0 + out_by,
                rotation: Quat::from_mat3(&glam::Mat3::from_cols(d, normal, d.cross(normal))),
                size: Vec3::new(pa.distance(pb) + 2.0 * past, thick, far - near),
                look: metal.clone(),
            }
        };
        // Lying on the slope, its underside just under the slope's top.
        let past = if i % 2 == 0 {
            curb_width + out_at(1)
        } else {
            curb_width
        };
        out.push(sheet(
            FLASH_SHEET / 2.0 - 0.005,
            curb_width,
            curb_width + reach,
            past,
            FLASH_SHEET,
        ));
        // Turned up against the curb's outer face.
        let up_past = if i % 2 == 0 {
            curb_width + FLASH_SHEET
        } else {
            curb_width
        };
        out.push(sheet(
            FLASH_UP / 2.0 - 0.005,
            curb_width,
            curb_width + FLASH_SHEET,
            up_past,
            FLASH_UP,
        ));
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
