//! Stoops (the whole house from the sidewalk, 2026-12-30): a door in an
//! outside wall whose floor stands over the ground outside steps down
//! onto a **landing** at its foot, a little under its threshold, wider
//! than the door and its casing, and from the landing's front **steps**
//! down to the ground, each the same height, each filled in down into the
//! ground as cast concrete is. A door that opens onto a porch's floor, or
//! that's within a step of the ground, has none; nor does one standing
//! higher over the ground than a stoop reaches (an upper storey's).
//!
//! It's the plinth's material (a brick plinth's stoop is brick), else
//! the foundation's, else concrete. A PlanOpening's `Stoop` asks for it.

use super::*;

/// Units the landing's top stands under the door's threshold.
const DROP: f32 = 0.1;
/// Units the landing reaches out from the wall's face.
const LANDING: f32 = 3.0;
/// Units the landing and steps reach past the casing on each side.
const SIDE: f32 = 0.9;
/// The tallest step, and each tread's depth.
const STEP_HEIGHT: f32 = 0.55;
const TREAD: f32 = 0.8;
/// Units into the ground under it each piece reaches.
const BELOW_GROUND: f32 = 0.5;
/// The least height over the ground worth a stoop, and the most one
/// climbs (about 1.75 m).
const LOWEST: f32 = 0.15;
const HIGHEST: f32 = 5.0;

/// The landing and steps outside `opening`, if it's a door asking for a
/// stoop that needs one.
pub(super) fn stoop_blocks(plan: &Plan, layout: &Layout, opening: &Opening) -> Vec<Block> {
    if opening.kind != OpeningKind::Door || !opening.details.stoop || opening.model.is_some() {
        return Vec::new();
    }
    let (Some(index), Some(hole)) = (
        opening.wall.and_then(|id| plan.wall_index(id)),
        plan.hole(opening),
    ) else {
        return Vec::new();
    };
    if hole.drive_through || !super::foundation::is_outside(plan, layout, index) {
        return Vec::new();
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    let side = super::openings::inside_side(plan, layout, opening);
    let out = -d.perp() * side;
    let face = wall.thickness / 2.0 + super::cladding::outside_reach(plan, index) + 0.002;
    let middle = (hole.from + hole.to) / 2.0;
    let half = (hole.to - hole.from) / 2.0 + hole.trim + SIDE;
    // On the plan, `u` along the wall from the door's middle and `v` out
    // from the wall's face.
    let at = |u: f32, v: f32| wall.start + d * (middle + u) + out * (face + v);
    if porches::floor_at(plan, layout, at(0.0, 0.3)) {
        return Vec::new();
    }
    let top = hole.sill - DROP;
    let lowest = |v0: f32, v1: f32| {
        let n = ((2.0 * half).ceil() as usize).clamp(2, 16);
        (0..=n)
            .flat_map(|k| {
                let u = -half + 2.0 * half * k as f32 / n as f32;
                [at(u, v0), at(u, (v0 + v1) / 2.0), at(u, v1)]
            })
            .map(|p| plan.ground_at(p))
            .fold(f32::MAX, f32::min)
    };
    let rise = top - plan.ground_at(at(0.0, LANDING + 0.5));
    if !(LOWEST..=HIGHEST).contains(&rise) {
        return Vec::new();
    }
    let look = plan
        .settings
        .plinth
        .as_ref()
        .map(|(_, layer)| {
            part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref())
        })
        .or_else(|| {
            plan.settings
                .foundation
                .as_ref()
                .map(|f| part(f.material, f.color, 0.0))
        })
        .unwrap_or_else(|| part(Material::Concrete, Color3::new(0.62, 0.62, 0.6), 0.0));
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let piece =
        |name: &'static str, (v0, v1): (f32, f32), high: f32, out_blocks: &mut Vec<Block>| {
            let bottom = lowest(v0, v1).min(high) - BELOW_GROUND;
            out_blocks.push(Block {
                name,
                center: lift(at(0.0, (v0 + v1) / 2.0), (high + bottom) / 2.0),
                rotation: turn(out),
                size: Vec3::new(v1 - v0, high - bottom, 2.0 * half),
                look: look.clone(),
            });
        };
    let mut blocks = Vec::new();
    piece("Stoop", (0.0, LANDING), top, &mut blocks);
    // Down from its front, each step the same height.
    let count = (rise / STEP_HEIGHT).ceil() as usize;
    let step = rise / count as f32;
    for k in 1..count {
        let v0 = LANDING + TREAD * (k - 1) as f32;
        piece(
            "StoopStep",
            (v0, v0 + TREAD),
            top - k as f32 * step,
            &mut blocks,
        );
    }
    blocks
}
