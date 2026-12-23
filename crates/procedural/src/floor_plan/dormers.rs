//! Dormers (world building, building list item 7): a **PlanDormer** is a
//! gabled dormer standing out of the slope of a gable or hip PlanRoof:
//! its front wall's middle at `Point` on the plan (on the slope over it),
//! `Width` across along the slope's eave, its front wall `Height` tall
//! above the slope there, under a little gable roof at `Pitch` whose
//! ridge runs up the main slope until it meets it, with a window in its
//! front unless `Window` is off.
//!
//! In the slope's frame (`u` along the eave from the point, `i` in from
//! the eave line, `y` up), with the main slope's surface at `S(i)`:
//! the front wall stands at `i0` from `S(i0)` up to the dormer's eaves
//! `e = S(i0) + Height`, its gable on up to the ridge `R = e + W/2 ·
//! tan(Pitch)`; the cheeks are triangles under the eaves, back to where
//! the main slope reaches `e` (`i_e`); the dormer's two slopes run from
//! its eaves (over the overhang) up to the ridge, back to where they meet
//! the main slope along its valleys, the ridge meeting it at `i_r`. The
//! main roof leaves the dormer's footprint out (`roofs::roof_blocks`
//! cuts its triangles round [`Dormer::hole`]): the front, the cheeks'
//! feet, and the two valleys to the ridge's end.

use super::skylights::{Slot, on_roofs, slope_under};
use super::roofs::Roof;
use super::*;

/// How thick a dormer's walls are, at most.
const DORMER_WALL: f32 = 0.5;
/// How far its little roof runs past its front and cheeks.
const DORMER_OVERHANG: f32 = 0.5;
/// Units from the window to the front wall's sides and eaves, and the
/// sill's height above the main slope.
const WINDOW_SIDE: f32 = 0.8;
const WINDOW_TOP: f32 = 0.6;
const WINDOW_SILL: f32 = 0.8;
/// A window frame's width and depth.
const FRAME: (f32, f32) = (0.25, 0.4);

/// One PlanDormer, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Dormer {
    pub id: InstanceId,
    pub at: Vec2,
    pub width: f32,
    pub height: f32,
    pub pitch: f32,
    pub window: bool,
    pub glass: GlassKind,
}

/// Where a dormer stands on a roof: the slope, and its sizes there.
pub(super) struct Placed {
    pub slot: Slot,
    /// Its front's distance in from the eave line, and the main slope's
    /// rise for each unit in.
    pub i0: f32,
    pub rise: f32,
}

impl Dormer {
    /// Where it stands on `roof`'s slopes `pitched`, if it's over one.
    pub(super) fn place(&self, pitched: &roofs::Pitched, roof: &Roof) -> Option<Placed> {
        let slot = slope_under(pitched, roof, self.at)?;
        let rise = roof.pitch.tan();
        if rise < 0.05 {
            return None;
        }
        Some(Placed {
            i0: (self.at - slot.eave).dot(slot.inward),
            slot,
            rise,
        })
    }

    /// Its own roof's rise for each unit across.
    fn own_rise(&self) -> f32 {
        self.pitch.clamp(5f32.to_radians(), 80f32.to_radians()).tan()
    }

    /// The footprint it takes out of the main roof, on the plan
    /// (anticlockwise): its front, its cheeks' feet back to where the
    /// main slope reaches its eaves, and the valleys to its ridge's end.
    pub(super) fn hole(&self, placed: &Placed) -> Vec<Vec2> {
        let Placed { slot, i0, rise } = placed;
        let w = self.width / 2.0;
        let i_e = i0 + self.height / rise;
        let i_r = i0 + (self.height + w * self.own_rise()) / rise;
        let at = |u: f32, i: f32| slot.eave + slot.along * u + slot.inward * i;
        let u0 = (self.at - slot.eave).dot(slot.along);
        vec![
            at(u0 - w, *i0),
            at(u0 + w, *i0),
            at(u0 + w, i_e),
            at(u0, i_r),
            at(u0 - w, i_e),
        ]
    }
}

/// Where `dormer` stands: on the first gable or hip roof of `plan` it's
/// over, and where that roof's slopes start.
fn placed<'a>(plan: &'a Plan, layout: &Layout, dormer: &Dormer) -> Option<(&'a Roof, f32, Placed)> {
    on_roofs(plan, layout, |roof, top, pitched| {
        Some((roof, top, dormer.place(pitched, roof)?))
    })
}

/// The footprint `dormer` takes out of its roof, on the plan, if it's
/// over a slope.
pub fn dormer_hole(plan: &Plan, layout: &Layout, dormer: &Dormer) -> Option<Vec<Vec2>> {
    placed(plan, layout, dormer).map(|(_, _, placed)| dormer.hole(&placed))
}

/// The walls, roof and window of `dormer`.
pub fn dormer_blocks(plan: &Plan, layout: &Layout, dormer: &Dormer) -> Vec<Block> {
    let Some((roof, top, placed)) = placed(plan, layout, dormer) else {
        return Vec::new();
    };
    let Placed { slot, i0, rise } = placed;
    let wall_look = plan.wall_look();
    let roof_look = part(roof.material, roof.color, 0.0).with_variant(roof.variant.as_deref());
    let thickness = roof.thickness.max(0.05);
    let wall = plan.settings.wall_thickness.min(DORMER_WALL);
    // The main slope's top surface `i` in from its eave line.
    let surface = |i: f32| top + i * rise + thickness / roof.pitch.cos();
    let (w, h) = (dormer.width / 2.0, dormer.height);
    let own = dormer.own_rise();
    let eaves = surface(i0) + h;
    let ridge = eaves + w * own;
    let i_e = i0 + h / rise;
    let i_r = i0 + (h + w * own) / rise;
    let u0 = (dormer.at - slot.eave).dot(slot.along);
    // A point in the slope's frame, on the plan with its height.
    let at = |u: f32, i: f32, y: f32| {
        let p = slot.eave + slot.along * (u0 + u) + slot.inward * i;
        Vec3::new(p.x, y, p.y)
    };
    let frame = Frame {
        origin: slot.eave + slot.along * u0 + slot.inward * i0,
        x: slot.along,
        z: slot.inward,
    };
    let mut out = Vec::new();
    let triangle = |out: &mut Vec<Block>, name, corners: [Vec3; 3], thick: f32, look: &Look| {
        let [a, b, c] = corners;
        for (center, rotation, size) in triangle_wedges(a, b, c, thick) {
            out.push(Block {
                name,
                center,
                rotation,
                size,
                look: as_wedge(look),
            });
        }
    };
    // The front wall from the main slope's underside up to the eaves,
    // round its window, and its gable up to the ridge.
    let foot = surface(i0) - thickness / roof.pitch.cos();
    let front = (0.0, wall);
    let window = dormer.window
        && w - WINDOW_SIDE > 0.4
        && h - WINDOW_SILL - WINDOW_TOP > 0.8;
    if window {
        let (left, right) = (-w + WINDOW_SIDE, w - WINDOW_SIDE);
        let (sill, head) = (surface(i0) + WINDOW_SILL, eaves - WINDOW_TOP);
        out.extend(frame.block("DormerWall", (-w, left), (foot, eaves), front, &wall_look));
        out.extend(frame.block("DormerWall", (right, w), (foot, eaves), front, &wall_look));
        out.extend(frame.block("DormerWall", (left, right), (foot, sill), front, &wall_look));
        out.extend(frame.block("DormerWall", (left, right), (head, eaves), front, &wall_look));
        // Its frame round the hole, standing out of the wall, and glass.
        let trim = part(Material::Wood, plan.settings.trim_color, 0.0);
        let (f, depth) = FRAME;
        let z = (-(depth - wall) / 2.0, wall + (depth - wall) / 2.0);
        for (x, y) in [
            ((left, left + f), (sill, head)),
            ((right - f, right), (sill, head)),
            ((left + f, right - f), (sill, sill + f)),
            ((left + f, right - f), (head - f, head)),
        ] {
            out.extend(frame.block("Frame", x, y, z, &trim));
        }
        let (material, color, transparency) = dormer.glass.look();
        out.extend(frame.block(
            "Glass",
            (left + f, right - f),
            (sill + f, head - f),
            (wall / 2.0 - 0.03, wall / 2.0 + 0.03),
            &part(material, color, transparency),
        ));
    } else {
        out.extend(frame.block("DormerWall", (-w, w), (foot, eaves), front, &wall_look));
    }
    let mid = wall / 2.0;
    triangle(
        &mut out,
        "DormerWall",
        [at(-w, i0 + mid, eaves), at(w, i0 + mid, eaves), at(0.0, i0 + mid, ridge)],
        wall,
        &wall_look,
    );
    // The cheeks: from the front back to where the slope reaches the
    // eaves, their feet down in the main roof.
    for side in [-1.0, 1.0] {
        let u = side * (w - mid);
        triangle(
            &mut out,
            "DormerWall",
            [
                at(u, i0, foot),
                at(u, i0, eaves),
                at(u, i_e, eaves - thickness / roof.pitch.cos()),
            ],
            wall,
            &wall_look,
        );
    }
    // Its roof: two slopes from its eaves (out over the overhang) up to
    // the ridge, back to the valleys where they meet the main slope. The
    // slopes' middles, half their thickness under the top.
    let o = DORMER_OVERHANG;
    let lift = thickness / 2.0 / own.atan().cos();
    let low = eaves - o * own;
    let i_low = i0 + (low - surface(i0)) / rise;
    for side in [-1.0, 1.0] {
        let edge = side * (w + o);
        let quad = [
            at(edge, i0 - o, low - lift),
            at(0.0, i0 - o, ridge - lift),
            at(0.0, i_r, ridge - lift),
            at(edge, i_low.max(i0 - o), low - lift),
        ];
        triangle(&mut out, "DormerRoof", [quad[0], quad[1], quad[2]], thickness, &roof_look);
        triangle(&mut out, "DormerRoof", [quad[0], quad[2], quad[3]], thickness, &roof_look);
    }
    out
}
