//! The third-person camera keeps out of walls (EA05-03): a ball swept from
//! where the camera looks back toward where it wants to be stops at the
//! first solid part, and the camera sits there; when the way clears it
//! eases back out. Every engine's follow camera does this (a "spring arm").
//!
//! Held within [`UNSEEN_WITHIN`] of where it looks, the camera is in the
//! character's head or right behind it, and hair, eyes and teeth fill the
//! view. Stopping it further out would put it through the wall, so hosts
//! leave the character out of that frame instead
//! (`Controllers::too_close_to_draw`), as other engines' cameras do.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_physics::{CastShape, QueryParams, shapecast};

/// The ball swept: the camera stays at least this far from a wall's face.
pub const CAMERA_RADIUS: f32 = 0.25;
/// Seconds the camera takes to ease back out to its whole distance once
/// nothing is in the way. Pulling in is at once, so a wall is never seen
/// through.
pub const EASE_OUT_SECONDS: f32 = 0.2;
/// A follow camera nearer than this to where it looks doesn't draw its own
/// character, in units: a head is about one across, so from here in it
/// fills the view, and under half of this the camera is inside it.
pub const UNSEEN_WITHIN: f32 = 1.5;

/// How far back from `look` along `back` (a unit vector) the camera can be,
/// up to `wanted`: as far as a ball of [`CAMERA_RADIUS`] goes before it
/// meets a solid, queryable part outside `character`.
pub fn clear_distance(
    world: &World,
    assets: &Assets,
    character: InstanceId,
    look: Vector3,
    back: Vector3,
    wanted: f32,
) -> f32 {
    if wanted <= 0.0 || !wanted.is_finite() {
        return wanted.max(0.0);
    }
    // Other characters aren't walls either, standing or lying: one knocked
    // down behind the player pulled the camera into their back.
    let mut filter: Vec<InstanceId> = crate::find::controllers(world)
        .into_iter()
        .filter_map(|controller| world.get(controller)?.parent())
        .filter(|&model| model != world.workspace())
        .collect();
    filter.push(character);
    let params = QueryParams {
        filter,
        respect_can_collide: true,
        respect_can_query: true,
        ..QueryParams::default()
    };
    let shape = CastShape::Ball {
        center: look,
        radius: CAMERA_RADIUS,
    };
    let sweep = Vector3::new(back.x * wanted, back.y * wanted, back.z * wanted);
    shapecast(world, assets, shape, sweep, &params)
        .map_or(wanted, |hit| hit.distance.clamp(0.0, wanted))
}

/// The camera's distance after `dt` seconds: in to `clear` at once, else
/// out toward it, the whole `wanted` distance in [`EASE_OUT_SECONDS`].
pub fn ease(current: f32, clear: f32, wanted: f32, dt: f32) -> f32 {
    if clear <= current {
        return clear;
    }
    let speed = wanted.max(1.0) / EASE_OUT_SECONDS;
    (current + speed * dt).min(clear)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_pulls_in_at_once_and_eases_out() {
        assert_eq!(ease(10.0, 2.5, 10.0, 1.0 / 60.0), 2.5);
        let mut distance = 2.5;
        let mut seconds = 0.0;
        while distance < 10.0 {
            distance = ease(distance, 10.0, 10.0, 1.0 / 60.0);
            seconds += 1.0 / 60.0;
        }
        assert!(seconds <= EASE_OUT_SECONDS + 0.02, "{seconds}");
        // Never further out than the way is clear.
        assert_eq!(ease(4.0, 4.5, 10.0, 1.0), 4.5);
    }
}
