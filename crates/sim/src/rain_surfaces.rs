//! What the rain round the listener falls on (Paul, 2026-12-24: rain on
//! metal, glass or other materials should sound different). Rays come
//! down through the rain at [`SAMPLES`] spots round the listener, a few a
//! frame, and each finds the first thing a drop would strike: a plant's
//! leaves, a part (its `FootstepSurface`, material variant or `Material`,
//! with glass and ice apart from stone), the ground (a Terrain's layers),
//! or water lying over it. Nearer spots count more, and a roof right over
//! the listener's head most of all (rain drumming on a tin roof is what's
//! heard under it). The audio crate's weather synth plays each surface's
//! own drops (`core::sound::rain`).

use std::sync::Arc;

use axcenity_assets::{AlphaMode, Assets, Model};
use axcenity_core::sound::rain::{RainMix, RainSurface, is_glass_name};
use axcenity_core::water::WaterCache;
use axcenity_core::{ClassName, Instance, Material, Value, Vector3, World};
use axcenity_physics::{FaceHit, QueryParams};

use crate::occlusion::in_a_character;

/// The spots the rays come down at: one over the listener, the rest in a
/// spiral out to [`REACH`].
pub const SAMPLES: usize = 24;
/// How many are cast a frame, in turn.
pub const RAYS_PER_FRAME: usize = 4;
/// How far round the listener the rain is listened to, in units (about
/// 5 m): past it, drops blur into the hiss.
const REACH: f32 = 14.0;
/// A spot this far off (units) counts half as much as one underfoot.
const NEAR: f32 = 5.0;
/// How high over the listener a ray starts, and how far it looks down.
const ABOVE: f32 = 40.0;
const DOWN: f32 = 80.0;
/// A roof over the listener's head counts as this many spots underfoot.
const ROOF: f32 = 6.0;
/// What's this much over the listener's ears is a roof, not the ground.
const OVERHEAD: f32 = 0.5;
/// The most things a ray passes (characters) before giving up.
const MOST_PASSED: usize = 4;
/// Under a roof, rays out level from the listener's ears find windows
/// the rain beats on (Paul, 2026-12-24: rain on glass "could work on
/// interior windows"): this many, all round, so far (units), a couple a
/// frame.
pub const WINDOWS: usize = 8;
const WINDOW_REACH: f32 = 10.0;
const WINDOWS_PER_FRAME: usize = 2;
/// A window near the listener counts as this many spots underfoot.
const WINDOW: f32 = 2.0;
/// How far past a window pane (units) the window rays look up for open
/// sky: just past it, then past eaves.
const PAST_THE_PANE: [f32; 3] = [0.5, 2.0, 4.0];
/// A part at least this see-through (`Transparency`) is a pane.
const SEE_THROUGH: f32 = 0.2;

/// What each spot's ray last found, as how much it counts and on what.
#[derive(Debug, Default)]
pub struct RainSurfaces {
    found: [Option<(RainSurface, f32)>; SAMPLES],
    seen: [bool; SAMPLES],
    next: usize,
    /// Each window ray's last find: how much a wet pane it met counts.
    windows: [f32; WINDOWS],
    next_window: usize,
    water: WaterCache,
    /// Rays cast in the last [`step`](Self::step).
    rays: usize,
}

impl RainSurfaces {
    /// Casts the next few rays round `listener` and gives the mix of
    /// surfaces the rain is heard on.
    pub fn step(&mut self, world: &World, assets: &Assets, listener: Vector3) -> RainMix {
        self.rays = 0;
        // At first, every spot at once; then a few a frame.
        let count = if self.seen.iter().all(|&seen| seen) {
            RAYS_PER_FRAME
        } else {
            SAMPLES
        };
        for _ in 0..count {
            let spot = self.next % SAMPLES;
            self.next = (spot + 1) % SAMPLES;
            self.found[spot] = self.look(world, assets, listener, spot);
            self.seen[spot] = true;
            self.rays += 1;
        }
        // Under a roof, the windows round about too.
        let sheltered = matches!(self.found[0], Some((_, weight)) if weight > 1.0);
        if sheltered {
            for _ in 0..WINDOWS_PER_FRAME {
                let ray = self.next_window;
                self.next_window = (ray + 1) % WINDOWS;
                self.windows[ray] = window(world, assets, listener, ray);
                self.rays += 2;
            }
        } else {
            self.windows = [0.0; WINDOWS];
        }
        let mut weights = [0.0f32; 7];
        for (surface, weight) in self.found.iter().flatten() {
            weights[surface.index()] += weight;
        }
        weights[RainSurface::Glass.index()] += self.windows.iter().sum::<f32>();
        RainMix::from_weights(weights)
    }

    /// Rays cast in the last [`step`](Self::step).
    pub fn rays(&self) -> usize {
        self.rays
    }

    /// What a drop falling at `spot` strikes first, and how much it counts.
    fn look(
        &mut self,
        world: &World,
        assets: &Assets,
        listener: Vector3,
        spot: usize,
    ) -> Option<(RainSurface, f32)> {
        let [x, z] = spot_offset(spot);
        let from = Vector3::new(listener.x + x, listener.y + ABOVE, listener.z + z);
        let mut params = QueryParams {
            respect_can_collide: true,
            crowns: true,
            ..QueryParams::default()
        };
        for _ in 0..MOST_PASSED {
            let FaceHit { hit, face } = axcenity_physics::raycast_faces(
                world,
                assets,
                from,
                Vector3::new(0.0, -DOWN, 0.0),
                &params,
            )?;
            // Rain on the player's own head isn't what's heard round it.
            if in_a_character(world, hit.instance) {
                params.filter.push(hit.instance);
                continue;
            }
            let surface = if hit.plant.is_some() {
                RainSurface::Leaves
            } else {
                self.surface_at(world, hit.instance, hit.position, face.as_ref())
            };
            let away = (x * x + z * z).sqrt();
            let mut weight = 1.0 / (1.0 + (away / NEAR).powi(2));
            if spot == 0 && hit.position.y > listener.y + OVERHEAD {
                weight *= ROOF;
            }
            return Some((surface, weight));
        }
        None
    }

    /// What rain sounds like on `instance` at `point`: water lying there,
    /// else the part's or the ground's own surface.
    fn surface_at(
        &mut self,
        world: &World,
        instance: axcenity_core::InstanceId,
        point: Vector3,
        face: Option<&(Arc<Model>, usize)>,
    ) -> RainSurface {
        // Just over the point, so a pool's surface counts, not its floor.
        let lifted = Vector3::new(point.x, point.y + 0.05, point.z);
        let (water, _) = self.water.update(world);
        if water.at(lifted).is_some() {
            return RainSurface::Water;
        }
        let Some(part) = world.get(instance) else {
            return RainSurface::Hard;
        };
        if part.class() == ClassName::Terrain {
            // The layer with the largest share where it lands.
            return axcenity_terrain::surfaces::ground_surfaces(world, instance, point)
                .into_iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(RainSurface::Soft, |(surface, _)| {
                    RainSurface::of_footstep(surface)
                });
        }
        if is_glass(part, face) {
            return RainSurface::Glass;
        }
        // A model's own material where it lands (a house's shingles or
        // tin roof), unless the part says otherwise.
        let marked = part.attribute("FootstepSurface").is_some();
        let named = face
            .and_then(|(model, primitive)| model.primitives.get(*primitive))
            .and_then(|primitive| RainSurface::from_name(&primitive.material.name));
        if let Some(surface) = named.filter(|_| !marked) {
            return surface;
        }
        RainSurface::of_footstep(axcenity_terrain::surfaces::part_surface(world, part))
    }
}

/// Whether rain on `part` (where a ray met `face` of its model, for a
/// MeshPart) beats on glass. Paul (2026-12-25): an imported house's
/// windows are only its model's materials, so they're known without
/// tagging each pane: a `Glass` or `Ice` part, a see-through one
/// (`Transparency` 0.2 to 0.98: a plain window pane), a model material
/// that's see-through (blended, under 95% opaque) or named as glass
/// (`core::sound::rain::is_glass_name`: "Glass", "WindowPane"...), a part
/// whose `FootstepSurface` attribute says glass, or a material the part's
/// `GlassMaterials` attribute names (comma-separated, for a model whose
/// names give no clue).
pub(crate) fn is_glass(part: &Instance, face: Option<&(Arc<Model>, usize)>) -> bool {
    if matches!(
        part.property("Material"),
        Some(Value::Material(Material::Glass | Material::Ice))
    ) {
        return true;
    }
    if part
        .attribute("FootstepSurface")
        .and_then(Value::as_str)
        .is_some_and(is_glass_name)
    {
        return true;
    }
    let see_through = part
        .property("Transparency")
        .and_then(Value::as_number)
        .is_some_and(|clear| (f64::from(SEE_THROUGH)..0.98).contains(&clear));
    if see_through {
        return true;
    }
    let Some(material) = face
        .and_then(|(model, primitive)| model.primitives.get(*primitive))
        .map(|primitive| &primitive.material)
    else {
        return false;
    };
    let listed = part
        .attribute("GlassMaterials")
        .and_then(Value::as_str)
        .is_some_and(|names| {
            names
                .split(',')
                .any(|name| name.trim().eq_ignore_ascii_case(&material.name))
        });
    let clear = matches!(material.alpha_mode, AlphaMode::Blend) && material.base_color[3] < 0.95;
    listed || clear || is_glass_name(&material.name)
}

/// How much the window ray `index` (level from the listener's ears, one
/// of [`WINDOWS`] all round) counts: a glass pane within [`WINDOW_REACH`]
/// with open sky over its far side, so the rain beats on it, by how near
/// it is; else 0.
fn window(world: &World, assets: &Assets, listener: Vector3, index: usize) -> f32 {
    let angle = std::f32::consts::TAU * index as f32 / WINDOWS as f32;
    let way = Vector3::new(angle.cos(), 0.0, angle.sin());
    let params = QueryParams {
        respect_can_collide: true,
        ..QueryParams::default()
    };
    let Some(FaceHit { hit, face }) = axcenity_physics::raycast_faces(
        world,
        assets,
        listener,
        Vector3::new(way.x * WINDOW_REACH, 0.0, way.z * WINDOW_REACH),
        &params,
    ) else {
        return 0.0;
    };
    let glass = world
        .get(hit.instance)
        .is_some_and(|part| is_glass(part, face.as_ref()));
    if !glass {
        return 0.0;
    }
    // Out past the pane, in the rain: open sky over it somewhere within a
    // few units, past the eaves that overhang most windows (Overgrown
    // Street's houses, 2026-12-25). A pane into another roofed room has
    // roof over all of them.
    let up = Vector3::new(0.0, ABOVE, 0.0);
    let open = PAST_THE_PANE.iter().any(|&past| {
        let beyond = Vector3::new(
            hit.position.x + way.x * past,
            hit.position.y,
            hit.position.z + way.z * past,
        );
        axcenity_physics::raycast_faces(world, assets, beyond, up, &params).is_none()
    });
    if !open {
        return 0.0;
    }
    let [dx, dz] = [hit.position.x - listener.x, hit.position.z - listener.z];
    let away = (dx * dx + dz * dz).sqrt();
    WINDOW / (1.0 + (away / NEAR).powi(2))
}

/// Where spot `index` is from the listener, along the ground (X and Z): 0
/// right over it, the rest on a sunflower spiral evenly out to [`REACH`].
fn spot_offset(index: usize) -> [f32; 2] {
    if index == 0 {
        return [0.0, 0.0];
    }
    let turn = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    let radius = REACH * (index as f32 / (SAMPLES - 1) as f32).sqrt();
    let angle = turn * index as f32;
    [radius * angle.cos(), radius * angle.sin()]
}
