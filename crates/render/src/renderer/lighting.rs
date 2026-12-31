//! Frame uniforms, tiled lights, shadow cascades and draw batches.
//!
//! CPU-side planning for one frame. The `Frame`, `Light` and instance layouts
//! must stay aligned with `shader.wgsl`. Shared GPU types live in `renderer.rs`.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use glam::camera::rh;
use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::draw_list::{
    Camera, ChannelMap, DrawItem, DrawList, LampOpening, LampRoom, Light, MAX_ROOM_CORNERS,
    MAX_ROOM_OPENINGS, MAX_ROOMS_KEPT_OUT, Material, PostProcessing, Shading, Shadows, Skin,
    TextureSource,
};
use crate::graphics::{AmbientOcclusion, EffectiveGraphics, ShadowMapSize, ShadowQuality};
use crate::{DecalRole, WeatherSurface};
use crate::{Projection, View};

use super::clusters::{BUILT_IN, Cluster};
use super::culling::{Bounds, CullingBounds, Frustum, ShadowView, Sphere};
use super::gpu_timer::DrawnPart;
use super::grid::GridMesh;
use super::lod::{Draw, NO_CLUSTER, OPAQUE};
use super::parallel::{
    map_each, map_heavy_parts, map_indexes, map_parts, sort_unstable, worth_sharing,
};
use super::posing::PENDING;
use super::skinning::JointRaw;
use super::terrain::LastArrays;
use super::terrain_blend::{BlendItem, GroundChunk};
use super::{
    Batch, CASCADE_SPLIT_BLEND, CLASSIC_CONTACT_SHADOW_LENGTH, CONTACT_SHADOW_LENGTH,
    CONTACT_SHADOW_THICKNESS, FAR_PLANE, FrameUniform, HEADSET_CASCADE_SPLIT_BLEND, InstanceRaw,
    LIGHT_SCALE, LIGHT_SLICE_NEAR, LIGHT_SLICES, LIGHTS_PER_TILE, LightRaw, MATERIAL_TEXTURES,
    MAX_CLUSTER_LIGHTS, MAX_LIGHTS, MAX_POINT_SHADOWS, MAX_SPOT_SHADOW_DEGREES, MAX_SPOT_SHADOWS,
    MAX_SUN_SIZE, MAX_TILES, MIN_TILE_SIZE, MapsUniform, MaterialKey, MeshKey, NEAR_PLANE,
    POINT_SHADOW_SPREAD, PointShadow, PostUniform, SHADING_CLOTH, SHADING_HAIR, SHADING_SKIN,
    SHADING_STANDARD, SHADING_TOON, SHADING_UNLIT, SHADOW_CASCADES, SHADOW_CASTER_RANGE,
    SpotShadow, StandInKey, WeatherBoxRaw,
};
use crate::{HairShading, SKIN_MAKEUP_LAYERS, SURFACE_PARAMETERS, SkinLayers};

/// The camera's view (world to view space) and projection (view to clip
/// space), for a desktop [`View`]: no roll, centred.
pub(super) fn camera_matrices(camera: &Camera, aspect: f32) -> (Mat4, Mat4) {
    view_matrices(camera, &View::default(), aspect)
}

/// The camera's view and projection as `view` turns and frames it (a
/// headset eye's, AXP1-E). Every pass reads the frame's camera matrices
/// from here, through [`list_matrices`] or [`view_projection`].
pub(super) fn view_matrices(camera: &Camera, view: &View, aspect: f32) -> (Mat4, Mat4) {
    let forward = camera.look_at - camera.position;
    let look = rh::view::look_at_mat4(camera.position, camera.look_at, view.up_for(forward));
    // wgpu uses DirectX-style clip space: depth from 0 to 1, Y up.
    let projection = match view.projection {
        Projection::Symmetric => rh::proj::directx::perspective(
            camera.fov_y_degrees.to_radians(),
            aspect,
            NEAR_PLANE,
            FAR_PLANE,
        ),
        Projection::Angles {
            left,
            right,
            up,
            down,
        } => rh::proj::directx::frustum(
            NEAR_PLANE * left.tan(),
            NEAR_PLANE * right.tan(),
            NEAR_PLANE * down.tan(),
            NEAR_PLANE * up.tan(),
            NEAR_PLANE,
            FAR_PLANE,
        ),
    };
    (look, reversed_depth(projection))
}

/// `projection` (DirectX-style, depth 0 near to 1 far) with its depth
/// reversed, 1 at the near plane and 0 at the far one ([`DEPTH_CLEAR`]).
/// Only depth's row changes, set outright: subtracting it from `w`'s
/// would take one nearly equal number from another and lose its last
/// digits.
pub(super) fn reversed_depth(mut projection: Mat4) -> Mat4 {
    projection.z_axis.z = NEAR_PLANE / (FAR_PLANE - NEAR_PLANE);
    projection.w_axis.z = NEAR_PLANE * FAR_PLANE / (FAR_PLANE - NEAR_PLANE);
    projection
}

/// The frame's camera matrices: [`view_matrices`] of its camera and view.
pub(super) fn list_matrices(list: &DrawList, aspect: f32) -> (Mat4, Mat4) {
    view_matrices(&list.camera, &list.view, aspect)
}

pub(super) fn view_projection(list: &DrawList, aspect: f32) -> Mat4 {
    let (view, projection) = list_matrices(list, aspect);
    projection * view
}

pub(super) fn camera_view_projection(camera: &Camera, aspect: f32) -> Mat4 {
    let (view, projection) = camera_matrices(camera, aspect);
    projection * view
}

/// The frame's picture's half extents as tangents, `(vertical, aspect)`:
/// see [`View::half_extent`].
pub(super) fn half_extent(list: &DrawList, aspect: f32) -> (f32, f32) {
    list.view.half_extent(list.camera.fov_y_degrees, aspect)
}

/// How strongly ambient occlusion darkens ambient light as drawn: the
/// world's strength (0 to 2), or 0 while the graphics settings have it off
/// (screen-space and ray traced alike).
pub(super) fn occlusion_drawn(list: &DrawList, graphics: &EffectiveGraphics) -> f32 {
    let strength = list.ambient.occlusion;
    let drawn =
        graphics.ambient_occlusion != AmbientOcclusion::Off || super::ray_ao::traced(graphics);
    if !drawn || !strength.is_finite() {
        return 0.0;
    }
    strength.clamp(0.0, 2.0)
}

/// The sun's shadows as drawn: the world's request, within the graphics
/// settings' ceiling. Shadows draw only if both allow them, at the smaller
/// distance, with the settings' map. `None` when they're off.
pub(super) fn shadows_drawn(
    world: Shadows,
    graphics: &EffectiveGraphics,
) -> Option<(Shadows, ShadowMapSize)> {
    let map = graphics.shadow_quality.map()?;
    let usable = world.enabled && world.distance.is_finite() && world.distance > 0.0;
    let distance = world.distance.min(graphics.shadow_distance);
    (usable && distance > 0.0).then_some((Shadows { distance, ..world }, map))
}

/// Whether contact shadows are drawn: when the world's shadows are on and
/// the graphics settings allow them, whatever the shadow maps' quality.
pub(super) fn contact_drawn(world: Shadows, graphics: &EffectiveGraphics) -> bool {
    world.enabled && graphics.contact_shadows
}

/// The world's post-processing, turned off if the graphics settings don't allow it.
pub(super) fn post_drawn(world: &PostProcessing, graphics: &EffectiveGraphics) -> PostProcessing {
    PostProcessing {
        enabled: world.enabled && graphics.post_processing,
        ..*world
    }
}

pub(super) fn frame_uniform(
    list: &DrawList,
    aspect: f32,
    graphics: &EffectiveGraphics,
) -> FrameUniform {
    let camera = &list.camera;
    let (view, projection) = list_matrices(list, aspect);
    let view_proj = projection * view;
    let sun_direction = list.sun.direction.normalize_or(Vec3::Y);
    let sun_radiance = linear_color(list.sun.color) * list.sun.intensity;
    let ambient = linear_color(list.ambient.color) * list.ambient.intensity;
    // A NaN or infinite wind would throw swaying plants out of sight.
    let wind = if list.wind.is_finite() {
        list.wind
    } else {
        Vec3::ZERO
    };
    let shadows = shadow_setup(
        list,
        shadows_drawn(list.shadows, graphics),
        (sun_direction, aspect),
        cascades_under_rays(list, graphics, aspect),
        graphics.headset,
    );
    let sky = &list.sky;
    let environment = if sky.environment_intensity.is_finite() {
        sky.environment_intensity.max(0.0)
    } else {
        0.0
    };

    let [rain, snowfall, ..] = precipitation_uniform(&list.weather);
    let (weather_boxes, weather_box_count) = weather_boxes_uniform(list, camera.position);
    let (water_ripples, water_ripple_count) = water_ripples_uniform(list, camera.position);
    let (water_wakes, water_wake_points, water_wake_count) =
        water_wakes_uniform(list, camera.position);
    let (section, section_planes) = section_uniform(list);
    let (plant_touches, plant_touch_bounds, plant_touch_count) =
        plant_touches_uniform(list, camera.position);

    FrameUniform {
        view_proj: view_proj.to_cols_array_2d(),
        camera_position: camera.position.extend(1.0).to_array(),
        sun_direction: sun_direction.extend(0.0).to_array(),
        sun_radiance: sun_radiance.extend(0.0).to_array(),
        ambient: ambient
            .extend(list.ambient.sky_occlusion.clamp(0.0, 1.0))
            .to_array(),
        cascades: shadows.cascades.map(|cascade| cascade.to_cols_array_2d()),
        cascade_texels: shadows.texels,
        cascade_depths: shadows.depths,
        shadow: shadows.settings,
        inv_view_proj: view_proj.inverse().to_cols_array_2d(),
        sky_top: linear_color(sky.top_color).extend(environment).to_array(),
        sky_horizon: linear_color(sky.horizon_color).extend(0.0).to_array(),
        sky_ground: linear_color(sky.ground_color).extend(0.0).to_array(),
        lights: [0; 4],
        spot_shadows: [Mat4::IDENTITY.to_cols_array_2d(); MAX_SPOT_SHADOWS],
        view: view.to_cols_array_2d(),
        // The scene's size is filled in when it's drawn.
        // y: 1 to shade with the occlusion's bent normal and its coloured
        // bounce (RP1), 0.75 with the bent normal only, 0 with neither.
        ambient_occlusion: [
            occlusion_drawn(list, graphics),
            if super::grounding_off() {
                0.0
            } else if super::ao_bounce_off() {
                0.75
            } else {
                1.0
            },
            1.0,
            1.0,
        ],
        // The environment maps fill these in when they're on.
        environment: [0.0; 4],
        sky_light: [[0.0; 4]; 9],
        reflection_probes: [0; 4],
        probes: Default::default(),
        point_shadows: Default::default(),
        contact: if super::grounding_off() {
            [
                f32::from(u8::from(contact_drawn(list.shadows, graphics))),
                CLASSIC_CONTACT_SHADOW_LENGTH,
                CONTACT_SHADOW_THICKNESS,
                0.0,
            ]
        } else {
            [
                f32::from(u8::from(contact_drawn(list.shadows, graphics))),
                CONTACT_SHADOW_LENGTH,
                CONTACT_SHADOW_THICKNESS,
                1.0,
            ]
        },
        light_probes: [0; 4],
        volumes: Default::default(),
        clock: [list.time, wind.x, wind.y, wind.z],
        // The sky's look fills this in.
        night: [0.0; 4],
        // So does the fog, which takes the sky's colors.
        fog: Default::default(),
        // And the clouds, which drift with the wind.
        clouds: Default::default(),
        weather: weather_uniform(&list.weather),
        weather_bounds: [0.0; 4],
        precipitation: [rain, snowfall, weather_box_count as f32, 0.0],
        // Filled in while ray traced shadows are drawn.
        ray_shadows: [0.0; 4],
        // And while ray traced reflections are.
        ray_reflections: [0.0; 4],
        // And while TAA is on (x and y) and the scene upscaled (z). w: how
        // often lightning flashes (`lightning` in lighting.wgsl).
        noise: [0.0, 0.0, 0.0, lightning_uniform(&list.weather)],
        leaves: leaf_light(),
        season: list.season.uniform(list.weather.snow),
        weather_boxes,
        // Filled in while the snow has prints.
        weather_prints: [0.0; 4],
        weather_far: [0.0; 4],
        // And while screen-space GI is gathered.
        screen_gi: [0.0, canopy_bounce_strength(), 0.0, 0.0],
        climate: climate_uniform(&list.weather, &list.season),
        wind_shelter: [0.0; 4],
        water_ripple_count: [water_ripple_count as f32, 0.0, 0.0, 0.0],
        water_ripples,
        water_wake_count: [water_wake_count as f32, 0.0, 0.0, 0.0],
        water_wakes,
        water_wake_points,
        section,
        section_planes,
        plant_touch: [plant_touch_count as f32, 0.0, 0.0, 0.0],
        plant_touch_bounds,
        plant_touches,
        // The sky's look fills this in too.
        ground_bounce: [0.0; 4],
        room_light: [0.0; 4],
        lamp_rooms: [0.0; 4],
    }
}

/// What pushes plants aside as `Frame::plant_touches` holds it, the box
/// round them all and how many: the [`crate::MAX_PLANT_TOUCHES`] nearest
/// `camera` (along the ground), leaving out any that aren't valid.
pub(super) fn plant_touches_uniform(
    list: &DrawList,
    camera: Vec3,
) -> (
    [[f32; 4]; 2 * crate::MAX_PLANT_TOUCHES],
    [[f32; 4]; 2],
    usize,
) {
    let mut out = [[0.0; 4]; 2 * crate::MAX_PLANT_TOUCHES];
    let mut touches: Vec<&crate::PlantTouch> = list
        .plant_touches
        .iter()
        .filter(|touch| touch.is_valid())
        .collect();
    let eye = Vec2::new(camera.x, camera.z);
    let away = |touch: &crate::PlantTouch| {
        let line = touch.to - touch.from;
        let along = line.length_squared();
        let t = if along > 1e-8 {
            ((eye - touch.from).dot(line) / along).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (touch.from + line * t).distance_squared(eye)
    };
    if touches.len() > crate::MAX_PLANT_TOUCHES {
        touches.sort_by(|a, b| away(a).total_cmp(&away(b)));
        touches.truncate(crate::MAX_PLANT_TOUCHES);
    }
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for (i, touch) in touches.iter().enumerate() {
        let strength = touch.strength.min(1.0);
        out[2 * i] = [touch.from.x, touch.from.y, touch.to.x, touch.to.y];
        out[2 * i + 1] = [
            touch.bottom,
            touch.top,
            touch.radius,
            if touch.trodden { -strength } else { strength },
        ];
        let (min, max) = touch.level_bounds();
        low = low.min(Vec3::new(min.x, touch.bottom, min.y));
        high = high.max(Vec3::new(max.x, touch.top, max.y));
    }
    let bounds = if touches.is_empty() {
        [[0.0; 4]; 2]
    } else {
        [low.extend(0.0).to_array(), high.extend(0.0).to_array()]
    };
    (out, bounds, touches.len())
}

/// `DrawList::section` as `Frame::section` and `Frame::section_planes`
/// hold it ([`crate::Section::cuts`]): a plane that isn't one is left out,
/// so a broken one doesn't hide everything.
pub(super) fn section_uniform(
    list: &DrawList,
) -> ([f32; 4], [[f32; 4]; crate::MAX_SECTION_PLANES]) {
    let mut planes = [[0.0; 4]; crate::MAX_SECTION_PLANES];
    let mut count = 0;
    for (slot, plane) in planes
        .iter_mut()
        .zip(list.section.iter().flat_map(|section| section.cuts()))
    {
        *slot = plane.normal.extend(plane.offset).to_array();
        count += 1;
    }
    ([count as f32, 0.0, 0.0, 0.0], planes)
}

/// The rings on water as `Frame::water_ripples` holds them, and how many:
/// the [`crate::MAX_WATER_RIPPLES`] nearest `camera`, leaving out any that
/// are over, too faint or not finite.
fn water_ripples_uniform(
    list: &DrawList,
    camera: Vec3,
) -> ([[f32; 4]; 2 * crate::MAX_WATER_RIPPLES], usize) {
    let mut out = [[0.0; 4]; 2 * crate::MAX_WATER_RIPPLES];
    let mut ripples: Vec<&crate::WaterRipple> = list
        .water_ripples
        .iter()
        .filter(|r| {
            r.center.is_finite()
                && r.age.is_finite()
                && (0.0..crate::WATER_RIPPLE_LIFE).contains(&r.age)
                && r.height.is_finite()
                && r.height > 0.0
                && r.size.is_finite()
                && r.size > 0.0
        })
        .collect();
    if ripples.len() > crate::MAX_WATER_RIPPLES {
        ripples.sort_by(|a, b| {
            a.center
                .distance_squared(camera)
                .total_cmp(&b.center.distance_squared(camera))
        });
        ripples.truncate(crate::MAX_WATER_RIPPLES);
    }
    for (i, ripple) in ripples.iter().enumerate() {
        out[2 * i] = ripple.center.extend(ripple.age).to_array();
        out[2 * i + 1] = [ripple.height, ripple.size, 0.0, 0.0];
    }
    (out, ripples.len())
}

/// Boats' wakes as `Frame::water_wakes` and `water_wake_points` hold
/// them, and how many: the [`crate::MAX_WATER_WAKES`] nearest `camera`,
/// sharing [`crate::MAX_WATER_WAKE_POINTS`] of their trails' newest points
/// (the nearest wake's first), leaving out any not finite.
type WakesUniform = (
    [[f32; 4]; 4 * crate::MAX_WATER_WAKES],
    [[f32; 4]; crate::MAX_WATER_WAKE_POINTS],
    usize,
);
pub(super) fn water_wakes_uniform(list: &DrawList, camera: Vec3) -> WakesUniform {
    let mut wakes = [[0.0; 4]; 4 * crate::MAX_WATER_WAKES];
    let mut points = [[0.0; 4]; crate::MAX_WATER_WAKE_POINTS];
    let mut shown: Vec<&crate::WaterWake> = list
        .water_wakes
        .iter()
        .filter(|w| {
            w.bow.is_finite()
                && w.heading.iter().all(|h| h.is_finite())
                && [w.length, w.beam, w.speed, w.churn]
                    .iter()
                    .all(|n| n.is_finite())
                && w.beam > 0.0
                && w.length > 0.0
        })
        .collect();
    shown.sort_by(|a, b| {
        a.bow
            .distance_squared(camera)
            .total_cmp(&b.bow.distance_squared(camera))
    });
    shown.truncate(crate::MAX_WATER_WAKES);
    let mut next = 0;
    for (k, wake) in shown.iter().enumerate() {
        // Each takes its share of what's left.
        let share = (crate::MAX_WATER_WAKE_POINTS - next) / (shown.len() - k);
        let first = next;
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        let (mut low, mut high) = (flat(wake.bow), flat(wake.bow));
        for point in wake.trail.iter().filter(|p| {
            p.at.is_finite()
                && p.speed.is_finite()
                && (0.0..crate::WATER_WAKE_LIFE).contains(&p.age)
        }) {
            let (at, age) = (point.at, point.age);
            if next - first >= share {
                break;
            }
            points[next] = [at.x, at.z, age, point.speed.max(0.0)];
            next += 1;
            // Its waves reach out a third of the way it went since.
            let reach = wake.beam + wake.speed.max(0.0) * age * 0.4;
            low = low.min(flat(at) - reach);
            high = high.max(flat(at) + reach);
        }
        let round = wake.beam.max(wake.length) * 1.5;
        low = low.min(flat(wake.bow) - round);
        high = high.max(flat(wake.bow) + round);
        wakes[4 * k] = [wake.bow.x, wake.bow.z, wake.heading[0], wake.heading[1]];
        wakes[4 * k + 1] = [
            wake.length,
            wake.beam,
            wake.speed,
            wake.churn.clamp(0.0, 1.0),
        ];
        wakes[4 * k + 2] = [low.x, low.y, high.x, high.y];
        wakes[4 * k + 3] = [first as f32, (next - first) as f32, 0.0, 0.0];
    }
    (wakes, points, shown.len())
}

/// How much of the snow a crown in leaf keeps off the ground (the
/// Weather's `CanopySnowShare` below its `OpenSnowShare`) a bare one still
/// does: its branches and twigs. Leafless woods hold nearly all the snow on
/// their floor; with the leafy crowns' share under every tree in winter,
/// Paul's Overgrown Street (2026-12-07) showed a forest floor two thirds
/// brown mud and leaves under trees that had dropped theirs.
pub(super) const BARE_CROWN_KEEPS: f32 = 0.2;

/// The share of the snow's thickness lying in the open and under a whole
/// canopy (less kept off as the season's deciduous crowns are bare,
/// [`BARE_CROWN_KEEPS`]), and the leaf litter and the share of it still bright, as
/// `Frame::climate` holds them (each 0 to 1; a NaN counts as the default).
fn climate_uniform(weather: &crate::Weather, season: &crate::Season) -> [f32; 4] {
    let share = |value: f32, default: f32| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            default
        }
    };
    let [open, canopy] = weather.snow_shares;
    let open = share(open, crate::DEFAULT_SNOW_SHARES[0]);
    let canopy = share(canopy, crate::DEFAULT_SNOW_SHARES[1]);
    // Bare deciduous crowns keep little snow off the floor: only their
    // branches catch it.
    let bare = season.uniform(weather.snow)[1];
    let keeps = 1.0 - (1.0 - BARE_CROWN_KEEPS) * bare;
    [
        open,
        open + (canopy - open) * keeps,
        share(season.litter, 0.0),
        share(season.litter_fresh, 0.0),
    ]
}

/// The weather boxes as `Frame::weather_boxes` holds them, and how many:
/// none while surfaces are dry and bare (the shaders skip the weather
/// then), and otherwise the [`crate::MAX_WEATHER_BOXES`] nearest `camera`
/// (inside one counting as 0 away), in the order the list has them, which
/// is the order they apply. One that can't be drawn is left out.
fn weather_boxes_uniform(
    list: &DrawList,
    camera: Vec3,
) -> ([WeatherBoxRaw; crate::MAX_WEATHER_BOXES], usize) {
    let mut raw = [WeatherBoxRaw::default(); crate::MAX_WEATHER_BOXES];
    if list.weather.is_clear() || list.weather_boxes.is_empty() {
        return (raw, 0);
    }
    // Each with its place in the list and how far outside it the camera is.
    let mut found: Vec<(usize, f32, WeatherBoxRaw)> = list
        .weather_boxes
        .iter()
        .filter_map(WeatherBoxRaw::new)
        .enumerate()
        .map(|(order, raw)| {
            let local = if camera.is_finite() {
                // `rows` is the box's matrix, a row to a vector.
                Vec3::from_array(
                    raw.rows
                        .map(|row| Vec4::from_array(row).dot(camera.extend(1.0))),
                )
            } else {
                Vec3::ZERO
            };
            let half_size = Vec3::new(raw.extent[0], raw.extent[1], raw.extent[2]);
            let outside = (local.abs() - half_size).max(Vec3::ZERO).length();
            (order, outside, raw)
        })
        .collect();
    if found.len() > crate::MAX_WEATHER_BOXES {
        // A stable sort: of two as near, the earlier is kept.
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.truncate(crate::MAX_WEATHER_BOXES);
        found.sort_by_key(|&(order, ..)| order);
    }
    for (slot, (_, _, weather_box)) in raw.iter_mut().zip(&found) {
        *slot = *weather_box;
    }
    (raw, found.len())
}

/// The weather as `Frame::weather` holds it: wetness and snow cover (each
/// held to 0 to 1), snow layer thickness in units (0 to 2, defaulting to
/// [`crate::DEFAULT_SNOW_THICKNESS`] when snow > 0 and thickness <= 0), and
/// `w` filled in by `ScenePipeline` when a valid `weather_field` is bound.
fn weather_uniform(weather: &crate::Weather) -> [f32; 4] {
    let share = |value: f32| if value > 0.0 { value.min(1.0) } else { 0.0 };
    let snow = share(weather.snow);
    let thickness = if weather.snow_thickness > 0.0 && weather.snow_thickness.is_finite() {
        weather.snow_thickness.min(2.0)
    } else if snow > 0.0 {
        crate::DEFAULT_SNOW_THICKNESS
    } else {
        0.0
    };
    [share(weather.wetness), snow, thickness, 0.0]
}

/// What falls now, as `Frame::precipitation` holds it: rain and snowfall,
/// each held to 0 to 1 (a NaN counts as none).
fn precipitation_uniform(weather: &crate::Weather) -> [f32; 4] {
    let share = |value: f32| if value > 0.0 { value.min(1.0) } else { 0.0 };
    [share(weather.rain), share(weather.snowfall), 0.0, 0.0]
}

/// How often lightning flashes, as `Frame::noise.w` holds it: 0 to 1 (a NaN
/// counts as never).
fn lightning_uniform(weather: &crate::Weather) -> f32 {
    if weather.lightning > 0.0 {
        weather.lightning.min(1.0)
    } else {
        0.0
    }
}

/// The lights to draw, and which of them reach each tile of the screen.
pub(super) struct PlannedLights {
    pub(super) lights: Vec<LightRaw>,
    /// The lights' clusters: for each of the [`LIGHT_SLICES`] of distance
    /// from the camera, nearest first, and each tile, row by row, one
    /// number: where its list starts in `tiles` (above 8 bits) and how many
    /// lights it lists (the low 8 bits, at most [`LIGHTS_PER_TILE`]). The
    /// lists follow, indexes into `lights`. See `cluster_header` (in tests).
    pub(super) tiles: Vec<u32>,
    pub(super) tile_size: u32,
    pub(super) tiles_across: u32,
    pub(super) tiles_down: u32,
    /// The rooms the lights drawn stay in (`DrawList::lamp_rooms`), as
    /// lighting.wgsl's `lamp_in_room` reads them: each its floor, ceiling,
    /// corners and openings, its corners two to an entry, then three
    /// entries for each opening open at all. `LightRaw::room[0]` is
    /// where a light's room starts.
    pub(super) lamp_rooms: Vec<[f32; 4]>,
    /// The spot lights casting shadows, by their layer of the spot shadow map.
    pub(super) spot_shadows: Vec<SpotShadow>,
    /// The point lights casting shadows, by their place in the point shadow
    /// map (six layers each).
    pub(super) point_shadows: Vec<PointShadow>,
}

/// Picks the lights to draw (the nearest [`MAX_LIGHTS`]) and sorts them into
/// clusters, so each pixel only loops over the few lights that can reach
/// it instead of all of them. A cluster is a screen tile between two
/// distances from the camera ([`light_slice`]): a light goes in every
/// cluster that its sphere of reach could touch, so a tile looking down a
/// long lit hall lists the far end's lamps for the far end's pixels, and
/// the near lamps in front of them only for the near ones. Clusters with
/// more than [`LIGHTS_PER_TILE`] keep the nearest ones to the camera. Of the spot lights that cast
/// shadows, the nearest in view get a layer of `quality`'s spot map each,
/// as many as it has, and likewise the point lights six layers each of its
/// point map; the rest light without shadows.
pub(super) fn plan_lights(
    list: &DrawList,
    aspect: f32,
    (width, height): (u32, u32),
    quality: ShadowQuality,
) -> PlannedLights {
    let camera = list.camera.position;
    let mut lights: Vec<&Light> = list
        .lights
        .iter()
        .filter(|light| {
            light.position.is_finite()
                && light.range.is_finite()
                && light.range > 0.0
                && light.brightness.is_finite()
                && light.brightness > 0.0
        })
        .collect();
    lights.sort_by(|a, b| {
        let (a, b) = (
            a.position.distance_squared(camera),
            b.position.distance_squared(camera),
        );
        a.total_cmp(&b)
    });
    lights.truncate(MAX_LIGHTS);

    let mut tile_size = MIN_TILE_SIZE;
    while (width.div_ceil(tile_size) * height.div_ceil(tile_size)) as usize > MAX_TILES {
        tile_size *= 2;
    }
    let (across, down) = (width.div_ceil(tile_size), height.div_ceil(tile_size));
    let mut planned = PlannedLights {
        lights: Vec::new(),
        tiles: Vec::new(),
        tile_size,
        tiles_across: across,
        tiles_down: down,
        lamp_rooms: Vec::new(),
        spot_shadows: Vec::new(),
        point_shadows: Vec::new(),
    };
    // Where each room is in `lamp_rooms`, once a light drawn is in it.
    let mut room_at: Vec<Option<f32>> = vec![None; list.lamp_rooms.len()];
    if lights.is_empty() || width == 0 || height == 0 {
        return planned;
    }

    let view_proj = view_projection(list, aspect);
    let tiles = (across * down) as usize;
    // Each slice's lights, nearest first, with the tiles they reach there.
    let mut slices: Vec<Vec<(u32, TileRect)>> = vec![Vec::new(); LIGHT_SLICES];
    let mut visits = 0;
    // Lights are nearest first, so the nearest that cast shadows get layers.
    let (spot_map, point_map) = (quality.spot_map(), quality.point_map());
    let spot_layers = spot_map.map_or(0, |map| (map.lights as usize).min(MAX_SPOT_SHADOWS));
    let point_lights = point_map.map_or(0, |map| (map.lights as usize).min(MAX_POINT_SHADOWS));
    for light in lights {
        let Some(whole) = light_tiles(view_proj, light, (width, height), tile_size) else {
            continue;
        };
        let index = planned.lights.len() as u32;
        let mut raw = light_raw(light);
        if let Some(room) = light.room.and_then(|room| {
            placed_lamp_room(
                &mut planned.lamp_rooms,
                &mut room_at,
                &list.lamp_rooms,
                room as usize,
            )
        }) {
            raw.room[0] = room;
        }
        // Ray traced shadows (LE1) trace every lamp that casts shadows.
        raw.shadow[2] = super::ray_shadows::traced_start(light);
        if planned.spot_shadows.len() < spot_layers
            && let Some(map) = spot_map
            && let Some((shadow, texel)) = spot_shadow(light, map.size)
        {
            raw.shadow = [
                planned.spot_shadows.len() as f32,
                texel,
                raw.shadow[2],
                raw.shadow[3],
            ];
            planned.spot_shadows.push(shadow);
        } else if planned.point_shadows.len() < point_lights
            && let Some(map) = point_map
            && let Some((shadow, texel)) = point_shadow(light, map.size)
        {
            raw.shadow = [
                planned.point_shadows.len() as f32,
                texel,
                raw.shadow[2],
                raw.shadow[3],
            ];
            planned.point_shadows.push(shadow);
        }
        planned.lights.push(raw);
        for (slice, rect) in
            light_spans(view_proj, light, camera, whole, (width, height), tile_size)
        {
            visits += rect_tiles(rect);
            slices[slice].push((index, rect));
        }
    }
    // Each slice's lists on their own: slices share nothing, so they're
    // shared among the threads when there's enough to do.
    let lists = super::parallel::map_each(&slices, visits > CLUSTER_VISITS_SHARED, |reaching| {
        slice_lists(reaching, tiles, across)
    });
    // Clusters slice by slice, nearest first, then their lists one after
    // another, while they fit.
    let headers = tiles * LIGHT_SLICES;
    let total: usize = lists.iter().map(|(_, entries)| entries.len()).sum();
    planned.tiles = vec![0; headers];
    planned.tiles.reserve(total.min(MAX_CLUSTER_LIGHTS));
    for (slice, (counts, entries)) in lists.iter().enumerate() {
        let mut taken = 0;
        for (tile, &count) in counts.iter().enumerate() {
            let count = count as usize;
            let kept = count.min(headers + MAX_CLUSTER_LIGHTS - planned.tiles.len());
            planned.tiles[slice * tiles + tile] = ((planned.tiles.len() as u32) << 8) | kept as u32;
            planned
                .tiles
                .extend_from_slice(&entries[taken..taken + kept]);
            taken += count;
        }
    }
    planned
}

/// Where cluster `header` (a number of [`PlannedLights::tiles`]) has its
/// list in `tiles`, and how many lights it lists.
#[cfg(test)]
pub(super) fn cluster_header(header: u32) -> (usize, usize) {
    ((header >> 8) as usize, (header & 255) as usize)
}

/// A light's first and last tile (column, row).
type TileRect = ((u32, u32), (u32, u32));

/// The tiles a light reaches in one slice: the slice, and its tiles.
type Span = (usize, TileRect);

/// Above this many tiles visited in all slices, planning the slices' lists
/// is shared among the threads (about a third of a millisecond of work).
const CLUSTER_VISITS_SHARED: usize = 100_000;

/// How many tiles `rect` covers.
fn rect_tiles(((x0, y0), (x1, y1)): TileRect) -> usize {
    ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize
}

/// One slice's clusters, from the lights `reaching` it (nearest first,
/// each with its tiles in this slice): how many each of its `tiles` lists
/// (`across` a row), and their lists one after another, the nearest
/// [`LIGHTS_PER_TILE`] each.
fn slice_lists(reaching: &[(u32, TileRect)], tiles: usize, across: u32) -> (Vec<u32>, Vec<u32>) {
    let each_tile = |rect: TileRect, visit: &mut dyn FnMut(usize)| {
        let ((x0, y0), (x1, y1)) = rect;
        for y in y0..=y1 {
            let row = (y * across) as usize;
            for x in x0..=x1 {
                visit(row + x as usize);
            }
        }
    };
    let mut counts = vec![0u32; tiles];
    for &(_, rect) in reaching {
        each_tile(rect, &mut |tile| {
            counts[tile] = (counts[tile] + 1).min(LIGHTS_PER_TILE as u32);
        });
    }
    let mut starts = Vec::with_capacity(tiles);
    let mut total = 0;
    for &count in &counts {
        starts.push(total);
        total += count as usize;
    }
    let mut entries = vec![0; total];
    let mut listed = vec![0u32; tiles];
    for &(index, rect) in reaching {
        each_tile(rect, &mut |tile| {
            if listed[tile] < counts[tile] {
                entries[starts[tile] + listed[tile] as usize] = index;
                listed[tile] += 1;
            }
        });
    }
    (counts, entries)
}

/// Where `light`'s sphere of reach could touch, slice by slice: in each of
/// [`light_slices`], the tiles of the part of the sphere between that
/// slice's distances from `camera`, within `whole` (the whole sphere's
/// tiles, [`light_tiles`]). A lamp near the camera covers most of the
/// screen close up, but its far edge only a little of it.
fn light_spans(
    view_proj: Mat4,
    light: &Light,
    camera: Vec3,
    whole: ((u32, u32), (u32, u32)),
    size: (u32, u32),
    tile_size: u32,
) -> Vec<Span> {
    let (to_light, distance) = (light.position - camera).normalize_and_length();
    let range = light.range;
    light_slices(light, camera)
        .filter_map(|slice| {
            let (near, far) = slice_reach(slice);
            let (start, end) = (distance - range, distance + range);
            let (near, far) = (near.max(start), far.min(end));
            // `light_slices` takes a slice a hair past the sphere's ends,
            // which it may only just miss: then the piece is the end it's
            // nearest, so a pixel there still finds the light (2026-12-29:
            // a streetlight's reach ending at 45.7082 beside a slice ending
            // at 45.7074 made `clamp` panic, closing the game).
            let (near, far) = match (near, far) {
                _ if near <= far => (near, far),
                _ if far >= end => (far, far),
                _ if near > far => (near, near),
                // Not a number: its whole tiles.
                _ => return Some((slice, whole)),
            };
            // The widest the sphere is seen from the camera between them,
            // as the cosine of the angle off the way to its middle: where a
            // line from the camera grazes it, or the nearest end to that.
            let grazing = (distance * distance - range * range).max(0.0).sqrt();
            let at = grazing.clamp(near, far).max(1e-3);
            let cos = (at * at + distance * distance - range * range) / (2.0 * at * distance);
            // Wide (or the camera inside it, or not a number): its whole tiles.
            if cos.is_nan() || cos <= 0.2 || !to_light.is_finite() {
                return Some((slice, whole));
            }
            // A sphere round that piece of the cone: from `near` along its
            // edge out to `far` along its middle, `far` round.
            let sin = (1.0 - cos * cos).max(0.0).sqrt();
            let middle = (near * cos + far) * 0.5;
            let half_length = (far - near * cos) * 0.5;
            let piece = Light {
                position: camera + to_light * middle,
                range: (half_length * half_length + far * sin * far * sin).sqrt(),
                ..*light
            };
            let (first, last) = light_tiles(view_proj, &piece, size, tile_size)?;
            let first = (first.0.max(whole.0.0), first.1.max(whole.0.1));
            let last = (last.0.min(whole.1.0), last.1.min(whole.1.1));
            (first.0 <= last.0 && first.1 <= last.1).then_some((slice, (first, last)))
        })
        .collect()
}

/// How far from the camera slice `slice` reaches: from, to.
fn slice_reach(slice: usize) -> (f32, f32) {
    let edge = |slice: usize| match slice {
        0 => 0.0,
        _ => LIGHT_SLICE_NEAR * 2f32.powf((slice - 1) as f32 * 0.5),
    };
    let far = if slice + 1 >= LIGHT_SLICES {
        f32::MAX
    } else {
        edge(slice + 1)
    };
    // A hair wider, as `light_slices`.
    (edge(slice) * 0.99, far * 1.01)
}

/// Which of the [`LIGHT_SLICES`] of distance from the camera `distance` is
/// in: the first reaches [`LIGHT_SLICE_NEAR`], and each after it √2 times
/// as far as the one before. As `light_slice` in lighting.wgsl.
pub(super) fn light_slice(distance: f32) -> usize {
    if distance.is_nan() || distance <= LIGHT_SLICE_NEAR {
        return 0;
    }
    let slice = (2.0 * (distance / LIGHT_SLICE_NEAR).log2()).floor() as usize + 1;
    slice.min(LIGHT_SLICES - 1)
}

/// The slices that `light`'s sphere of reach could touch, seen from
/// `camera`: a hair wider than the sphere, so a pixel on the sphere's
/// edge that the shader puts in the next slice still finds it.
fn light_slices(light: &Light, camera: Vec3) -> std::ops::RangeInclusive<usize> {
    let middle = light.position.distance(camera);
    light_slice((middle - light.range) * 0.99)..=light_slice((middle + light.range) * 1.01)
}

/// The most entries the lamps' rooms take in a frame (256 KB): past it,
/// the lamps of rooms left out light as far as their range.
pub(super) const MOST_LAMP_ROOM_ENTRIES: usize = 16_384;

/// Adds `room` to `entries` as lighting.wgsl's `lamp_in_room` reads it,
/// and gives where it starts, or `None` (leaving `entries` as it was) if
/// it has too few or too many corners, any that isn't a number, or there's
/// no room left for it ([`MOST_LAMP_ROOM_ENTRIES`]).
pub(super) fn add_lamp_room(entries: &mut Vec<[f32; 4]>, room: &LampRoom) -> Option<f32> {
    let corners = &room.outline;
    let finite = |v: Vec3| v.is_finite();
    if corners.len() < 3
        || corners.len() > MAX_ROOM_CORNERS
        || corners.iter().flatten().any(|c| !c.is_finite())
        || room.floor.is_nan()
        || room.ceiling.is_nan()
    {
        return None;
    }
    let openings: Vec<&LampOpening> = room
        .openings
        .iter()
        .filter(|o| o.open > 0.0 && finite(o.corner) && finite(o.along) && finite(o.up))
        .take(MAX_ROOM_OPENINGS)
        .collect();
    let size = 1 + corners.len().div_ceil(2) + openings.len() * 3;
    if entries.len() + size > MOST_LAMP_ROOM_ENTRIES {
        return None;
    }
    let first = entries.len();
    // An open roof's ceiling: high over anything, a number the GPU reads.
    let height = |y: f32| y.clamp(-1e9, 1e9);
    entries.push([
        height(room.floor),
        height(room.ceiling),
        corners.len() as f32,
        openings.len() as f32,
    ]);
    for pair in corners.chunks(2) {
        let second = pair.get(1).copied().unwrap_or(pair[0]);
        entries.push([pair[0][0], pair[0][1], second[0], second[1]]);
    }
    for opening in openings {
        entries.push(opening.corner.extend(opening.open.min(1.0)).to_array());
        entries.push(opening.along.extend(0.0).to_array());
        entries.push(opening.up.extend(0.0).to_array());
    }
    Some(first as f32)
}

/// Where room `index` of `rooms` starts in `entries`, added the first time
/// a light drawn is in it (`room_at` keeps where each went). A lamp
/// outdoors' room ([`LampRoom::keeps_out_of`]) adds the rooms it keeps out
/// of first, then its own entry: 0, 0, minus how many, 0, then their places
/// four to an entry (lighting.wgsl's `lamp_in_room`).
fn placed_lamp_room(
    entries: &mut Vec<[f32; 4]>,
    room_at: &mut [Option<f32>],
    rooms: &[LampRoom],
    index: usize,
) -> Option<f32> {
    if let Some(at) = *room_at.get(index)? {
        return Some(at);
    }
    let room = &rooms[index];
    let at = if room.keeps_out_of.is_empty() {
        add_lamp_room(entries, room)
    } else {
        let places: Vec<f32> = (room.keeps_out_of.iter())
            .map(|&kept| kept as usize)
            .filter(|&kept| rooms.get(kept).is_some_and(|r| r.keeps_out_of.is_empty()))
            .take(MAX_ROOMS_KEPT_OUT)
            .filter_map(|kept| placed_lamp_room(entries, room_at, rooms, kept))
            .collect();
        let size = 1 + places.len().div_ceil(4);
        if places.is_empty() || entries.len() + size > MOST_LAMP_ROOM_ENTRIES {
            None
        } else {
            let first = entries.len();
            entries.push([0.0, 0.0, -(places.len() as f32), 0.0]);
            for four in places.chunks(4) {
                let mut entry = [-1.0; 4];
                entry[..four.len()].copy_from_slice(four);
                entries.push(entry);
            }
            Some(first as f32)
        }
    };
    room_at[index] = at;
    at
}

/// The first and last tile (column, row) a light's sphere of reach could
/// touch, or `None` if it's entirely out of view. Works from the sphere's
/// bounding box, which is slightly generous but never misses.
pub(super) fn light_tiles(
    view_proj: Mat4,
    light: &Light,
    (width, height): (u32, u32),
    tile_size: u32,
) -> Option<((u32, u32), (u32, u32))> {
    let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let mut behind = 0;
    for corner in 0..8 {
        let offset = Vec3::new(
            if corner & 1 == 0 { -1.0 } else { 1.0 },
            if corner & 2 == 0 { -1.0 } else { 1.0 },
            if corner & 4 == 0 { -1.0 } else { 1.0 },
        );
        let clip = view_proj * (light.position + offset * light.range).extend(1.0);
        if clip.w <= NEAR_PLANE * 0.5 {
            behind += 1;
            continue;
        }
        let ndc = Vec2::new(clip.x, clip.y) / clip.w;
        min = min.min(ndc);
        max = max.max(ndc);
    }
    if behind == 8 {
        return None;
    }
    // A box that reaches behind the camera could cover anywhere on screen.
    if behind > 0 {
        (min, max) = (Vec2::splat(-1.0), Vec2::splat(1.0));
    }
    if max.x < -1.0 || min.x > 1.0 || max.y < -1.0 || min.y > 1.0 {
        return None;
    }
    let to_pixels = |ndc: Vec2| {
        Vec2::new(
            (ndc.x * 0.5 + 0.5) * width as f32,
            (0.5 - ndc.y * 0.5) * height as f32,
        )
    };
    let (a, b) = (to_pixels(min), to_pixels(max));
    let tile = |pixel: f32, limit: u32| -> u32 {
        ((pixel / tile_size as f32).floor().max(0.0) as u32).min(limit.div_ceil(tile_size) - 1)
    };
    // The screen's Y grows downward, so the NDC maximum is the top.
    Some((
        (tile(a.x, width), tile(b.y, height)),
        (tile(b.x, width), tile(a.y, height)),
    ))
}

pub(super) fn light_raw(light: &Light) -> LightRaw {
    let radiance = linear_color(light.color) * light.brightness * LIGHT_SCALE;
    let mut rect = [0.0; 4];
    // A point or spot light's bulb, in the fourth number (`lamp_is_sized`
    // in lighting.wgsl).
    if light.radius.is_finite() {
        rect[3] = light.radius.max(0.0);
    }
    let (cone_edge, direction, cone_inner) = match (light.cone, light.rect) {
        (None, None) => (-2.0, Vec3::NEG_Y, 0.0),
        (None, Some(area)) => {
            let facing = area.direction.normalize_or(Vec3::NEG_Y);
            // Square to the way it faces, however `right` was given.
            let right = (area.right - facing * area.right.dot(facing))
                .normalize_or(facing.any_orthogonal_vector());
            let half_width = area.width.max(0.0) * 0.5;
            rect = (right * half_width)
                .extend(area.height.max(0.0) * 0.5)
                .to_array();
            (-3.0, facing, 0.0)
        }
        (Some(cone), _) => {
            let half = (cone.angle_degrees.clamp(1.0, 179.0) * 0.5).to_radians();
            // The inner edge, where the fade starts; a hair inside the outer
            // one at least, so the smoothstep between them stays defined.
            let softness = if cone.softness.is_finite() {
                cone.softness.clamp(0.0, 1.0)
            } else {
                0.2
            };
            let inner = (half * (1.0 - softness)).min(half - 1e-4).max(0.0);
            (
                half.cos(),
                cone.direction.normalize_or(Vec3::NEG_Y),
                inner.cos(),
            )
        }
    };
    LightRaw {
        position_range: light.position.extend(light.range).to_array(),
        radiance_cone: radiance.extend(cone_edge).to_array(),
        direction_inner: direction.extend(cone_inner).to_array(),
        shadow: [-1.0, 0.0, 0.0, light.highlights.code()],
        rect,
        // No room: `plan_lights` gives it its room's place.
        room: [-1.0, 0.0, 0.0, 0.0],
    }
}

/// A spot light's shadow view, if it casts shadows, with the width of one of
/// its `size`² map's texels per unit from the light. The view looks down
/// the beam with a perspective as wide as the cone (at most
/// [`MAX_SPOT_SHADOW_DEGREES`]), from the shadows' near distance out to the
/// light's range.
pub(super) fn spot_shadow(light: &Light, size: u32) -> Option<(SpotShadow, f32)> {
    let cone = light.cone?;
    let shadows = cone.shadows?;
    let direction = cone.direction.normalize_or(Vec3::NEG_Y);
    let angle = cone.angle_degrees.clamp(1.0, 179.0);
    // A little wider than the beam, so filtering at its edge stays inside.
    let fov = (angle * 1.05).min(MAX_SPOT_SHADOW_DEGREES).to_radians();
    let near = if shadows.near.is_finite() {
        shadows.near.max(0.05)
    } else {
        0.05
    };
    if near >= light.range {
        return None;
    }
    let up = if direction.y.abs() > 0.99 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let view = rh::view::look_at_mat4(light.position, light.position + direction, up);
    let projection = rh::proj::directx::perspective(fov, 1.0, near, light.range);
    let texel = 2.0 * (fov * 0.5).tan() / size as f32;
    let shadow = SpotShadow {
        view_proj: projection * view,
        bounds: cone_bounds(light.position, direction, angle, light.range),
    };
    Some((shadow, texel))
}

/// A point light's six shadow views, if it casts shadows, with the width of
/// one of its `size`² faces' texels per unit from the light. Each face
/// looks along one way of a world axis (+X, -X, +Y, -Y, +Z, -Z), a little
/// over 90° wide ([`POINT_SHADOW_SPREAD`]), from that side's near distance
/// out to the light's range.
pub(super) fn point_shadow(light: &Light, size: u32) -> Option<(PointShadow, f32)> {
    if light.cone.is_some() {
        return None;
    }
    let shadows = light.point_shadows?;
    let fov = 2.0 * POINT_SHADOW_SPREAD.atan();
    let axes = [
        (Vec3::X, Vec3::NEG_Y),
        (Vec3::NEG_X, Vec3::NEG_Y),
        (Vec3::Y, Vec3::Z),
        (Vec3::NEG_Y, Vec3::NEG_Z),
        (Vec3::Z, Vec3::NEG_Y),
        (Vec3::NEG_Z, Vec3::NEG_Y),
    ];
    let mut faces = [Mat4::IDENTITY; 6];
    for (face, ((direction, up), near)) in faces.iter_mut().zip(axes.into_iter().zip(shadows.near))
    {
        // Past the range nothing is lit, so that side casts nothing.
        let near = if near.is_finite() {
            near.max(0.05)
        } else {
            0.05
        };
        let near = near.min(light.range * 0.99);
        let view = rh::view::look_at_mat4(light.position, light.position + direction, up);
        let projection = rh::proj::directx::perspective(fov, 1.0, near, light.range);
        *face = projection * view;
    }
    let texel = 2.0 * POINT_SHADOW_SPREAD / size as f32;
    let shadow = PointShadow {
        faces,
        bounds: (light.position, light.range),
    };
    Some((shadow, texel))
}

/// The smallest sphere around a beam from `apex` along `direction`,
/// `angle_degrees` wide, reaching `range` units: the part of the light's
/// sphere of reach inside the cone.
pub(super) fn cone_bounds(
    apex: Vec3,
    direction: Vec3,
    angle_degrees: f32,
    range: f32,
) -> (Vec3, f32) {
    let half = (angle_degrees * 0.5).to_radians();
    let (sin, cos) = half.sin_cos();
    if half <= std::f32::consts::FRAC_PI_4 {
        // Narrow: the sphere through the apex and the far rim.
        let radius = range / (2.0 * cos);
        (apex + direction * radius, radius)
    } else if half < std::f32::consts::FRAC_PI_2 {
        // Wide: the sphere around the rim, which holds the apex and the cap.
        (apex + direction * range * cos, range * sin)
    } else {
        (apex, range)
    }
}

/// One shadow view's casters: their instance data and how they're drawn.
#[derive(Default)]
pub(super) struct ViewCasters {
    /// Their instances, in the order of `groups` (one piece).
    pub(super) instances: Vec<Vec<InstanceRaw>>,
    /// Which casters to draw, one group per mesh and cut-out material as
    /// this view draws them, counting from the view's first instance:
    /// whole casters first, then cut-outs by material.
    pub(super) groups: Vec<(CasterGroup, Range<u32>)>,
    /// How many of `groups`, from the first, hold only casters that stay
    /// still. The moving ones (posed, or swaying in the wind or as
    /// something pushes through: `lamp_shadows::moves`) come after them: a
    /// lamp's view draws them every frame over its still ones kept, a sun
    /// cascade draws again only where they are and were
    /// (renderer/lamp_shadows.rs).
    pub(super) still_groups: usize,
    /// How many casters were left out.
    pub(super) left_out: u32,
    /// Each instance's bounding sphere, in the order of `instances`: a
    /// sun cascade redrawn in part keeps only the casters that reach the
    /// part (`SunDraw::InPart`). Empty for a reflection probe's face.
    pub(super) spheres: Vec<Sphere>,
    /// Where something pushing through plants bends them in a sun
    /// cascade's view ([`touched_areas`]): its still plants' shadows
    /// change there, so it's drawn again there as round its moving
    /// casters. Empty for a lamp's view, which draws a touched plant with
    /// its moving casters.
    pub(super) bent: Vec<Sphere>,
}

/// Round each of `touches` (`DrawList::plant_touches`) that reaches a
/// swaying plant among `casters`, the sphere its plants' corners can be
/// pushed within (shader.wgsl's `touched_plant`): corners resting within
/// its radius and out over a soft edge of 0.1 + 0.15 of the plant's
/// height, between a quarter unit under its bottom and a tenth over its
/// top, moved aside and down by at most a unit each. So a character among
/// trees bends what's within a few units of it, not the whole of each tree,
/// whose bounding sphere (reaching as far as a push or the wind could bend
/// it, `Sway::reach`) is most of the nearest cascade: counted moving, the
/// trees round a standing character drew the two nearest cascades whole in
/// Play (PR 2068).
pub(super) fn touched_areas(casters: &[Vec<Caster>], touches: &[crate::PlantTouch]) -> Vec<Sphere> {
    if touches.is_empty() {
        return Vec::new();
    }
    // The tallest swaying plant each touch reaches, by touch.
    let mut tallest = vec![None::<f32>; touches.len()];
    for caster in casters.iter().flatten() {
        let sway = caster.raw.sway;
        if sway[2] <= 0.0 || sway[1] <= 0.0 {
            continue;
        }
        for (touch, tallest) in touches.iter().zip(&mut tallest) {
            if reaches(caster.sphere, touch) {
                let height = 1.0 / sway[1];
                *tallest = Some(tallest.map_or(height, |was: f32| was.max(height)));
            }
        }
    }
    (touches.iter().zip(tallest))
        .filter_map(|(touch, tallest)| {
            let soft = 0.1 + 0.15 * tallest?;
            // A unit aside and down at most, and a little more for rounding.
            let (min, max) = touch.level_bounds();
            let grow = Vec2::splat(soft + 1.1);
            let (min, max) = (min - grow, max + grow);
            let low = Vec3::new(min.x, touch.bottom - 0.25 - 1.1, min.y);
            let high = Vec3::new(max.x, touch.top + 0.1 + 0.1, max.y);
            Some(((low + high) * 0.5, (high - low).length() * 0.5))
        })
        .collect()
}

/// Whether `touch` reaches a caster in `sphere`: their boxes meet.
fn reaches((center, radius): Sphere, touch: &crate::PlantTouch) -> bool {
    let (min, max) = touch.level_bounds();
    let at = Vec2::new(center.x, center.z);
    at.cmpge(min - radius).all()
        && at.cmple(max + radius).all()
        && center.y + radius >= touch.bottom
        && center.y - radius <= touch.top
}

/// What makes a caster's shadow move every frame, for a shadow view to
/// draw it apart from the still ones ([`ViewCasters::still_groups`]).
#[derive(Clone, Copy, Default)]
pub(super) struct Movers<'a> {
    /// The wind blows: what sways moves with the clock.
    pub(super) windy: bool,
    /// What pushes through plants (`DrawList::plant_touches`): in a lamp's
    /// view a swaying caster it reaches moves; a sun cascade draws again
    /// where it bends them (`bent`). A character stands among plants all
    /// through Play, so counting every plant as moving then drew the
    /// cascades whole.
    pub(super) touches: &'a [crate::PlantTouch],
    /// Where `touches` bend plants ([`touched_areas`]).
    pub(super) bent: &'a [Sphere],
    /// Whether a caster moved lately, `None` for none: it was placed
    /// elsewhere (a car driving, a door swinging), or its mesh's corners
    /// were written over (cloth, a rope: `GpuMesh::bent_at`). A garment
    /// simulated as cloth is a new mesh each frame with the same key, in
    /// the world: counted still, it changed every cascade's fingerprint
    /// every frame, and in Play no cascade was ever kept or drawn in part
    /// (PR 2068).
    pub(super) lately: Option<&'a (dyn Fn(&Caster) -> bool + Sync)>,
}

impl Movers<'_> {
    /// Why `caster`'s shadow moves every frame in a sun cascade, `None`
    /// if it stays still there: for `AXCENITY_SHADOW_MOVERS`
    /// (`lamp_shadows::movers_due`).
    pub(super) fn why(&self, caster: &Caster) -> Option<&'static str> {
        let posed =
            caster.raw.skin[1] != 0 && !super::foliage::at_rest_with_data(caster.raw.skin[1]);
        if posed {
            Some("posed")
        } else if self.windy && caster.raw.sway[2] > 0.0 {
            Some("swaying in the wind")
        } else if self.lately.is_some_and(|lately| lately(caster)) {
            Some("moved or bent lately")
        } else {
            None
        }
    }

    /// Whether `caster`'s shadow moves every frame (`lamp_shadows::moves`,
    /// or it moved lately), and in a `lamp`'s view also a swaying caster
    /// something pushes through.
    pub(super) fn move_it(&self, caster: &Caster, lamp: bool) -> bool {
        super::lamp_shadows::moves(&caster.raw, self.windy)
            || (lamp
                && caster.raw.sway[2] > 0.0
                && self
                    .touches
                    .iter()
                    .any(|touch| reaches(caster.sphere, touch)))
            || self.lately.is_some_and(|lately| lately(caster))
    }
}

/// The mesh on the GPU with a full mesh's clusters, by the full mesh: it,
/// or its page (`VirtualGeometry::resident_mesh`).
pub(super) type ClusteredMesh<'a> = &'a (dyn Fn(MeshKey) -> Option<MeshKey> + Sync);

/// Each of `views`' casters, grouped by how they're drawn: every caster of
/// one mesh and cut-out material in one instanced draw, whole casters
/// first, then cut-outs by material, so the pipeline and material change
/// as few times as they can. A shadow map keeps the nearest depth whatever
/// the order its casters are drawn in, so this draws the same map as the
/// plan's own order (the camera's distance bands first, which cut each
/// mesh's casters into a run per band: 5,776 draws in Desert Homestead's
/// cascades where grouping makes 1,695).
///
/// A cut-out casts through its holes in a lamp's view and in the sun's
/// first `cut_out_cascades` cascades, and whole past them, unless it's a
/// hair card or near the end of its shadow's reach
/// ([`CutOutCaster::every_cascade`]). Every view puts the casters that
/// move every frame last ([`Movers`]: posed, swaying while the wind blows
/// or something pushes through plants, or bent lately).
/// Each view and each share of the casters is its own job for the CPU's
/// threads.
///
/// With `clustered` (which gives the mesh on the GPU with a full mesh's
/// clusters: it, or its page), a whole caster whose full mesh has one is
/// cast with that mesh, which the shadow pass draws as a cut of its
/// clusters for the view
/// (`VirtualGeometry::plan_shadows`), unless the farthest cascade casts
/// its stand-in.
pub(super) fn casters_in_views(
    casters: &[Vec<Caster>],
    views: &[ShadowView],
    cut_out_cascades: usize,
    movers: Movers<'_>,
    (by_map_size, clustered): (Option<FarCascadeLods<'_>>, Option<ClusteredMesh<'_>>),
) -> Vec<ViewCasters> {
    let share = worth_sharing(casters.iter().map(Vec::len).sum());
    let views: Vec<(usize, &ShadowView)> = views.iter().enumerate().collect();
    map_each(&views, share, |&(index, view)| {
        if matches!(view, ShadowView::Skipped) {
            return ViewCasters::default();
        }
        let lamp = matches!(view, ShadowView::Lamp(..));
        let near = lamp || index < cut_out_cascades;
        // The farthest cascade draws each caster at the level of detail its
        // size in that map calls for, where that's simpler than the
        // camera's and its mesh is on the GPU, and every cascade draws a
        // plant's so ([`FarCascadeLods::mesh`]).
        // In the farthest, a caster drawn at `STAND_IN_LEVEL` or simpler is
        // cast by its stand-in, if it has one (`MeshSource::stand_in`).
        let lods = by_map_size.as_ref().filter(|_| !lamp);
        // The mesh it's drawn with in this view and the material it's drawn
        // through (`None` whole), or `None` to leave it out. A stand-in's
        // cut-out cards are always drawn through their holes: drawn whole,
        // a few big cards would cast big squares.
        // And whether it casts a plant's leaves fuller: when one of its
        // simpler copies or its stand-in casts them (`fs_shadow_cut_out`).
        let how = |caster: &Caster| -> Option<(MeshKey, Option<u32>, bool)> {
            let (mesh, stand_in) = match lods {
                Some(lods) => lods.mesh(caster, index)?,
                None => (caster.mesh, false),
            };
            let fuller = caster.plant && (caster.level > 0 || mesh != caster.mesh);
            let material = caster
                .cut_out
                .filter(|cut_out| stand_in || near || cut_out.every_cascade)
                .map(|cut_out| cut_out.material);
            // Through its holes too (CA3): a cut-out's clusters keep each
            // leaf's outline.
            let full = caster
                .clusters
                .filter(|_| !stand_in)
                .and_then(|full| clustered.and_then(|clustered| clustered(full)));
            let fuller = fuller && full.is_none();
            Some((full.unwrap_or(mesh), material, fuller))
        };
        // Each share's casters that reach the view, with what they're
        // sorted by: how they're drawn, then where they are among the
        // casters (`caster_order`).
        let firsts: Vec<u32> = casters
            .iter()
            .scan(0, |first, piece| {
                let this = *first;
                *first += piece.len() as u32;
                Some(this)
            })
            .collect();
        let pieces: Vec<(u32, &Vec<Caster>)> = firsts.into_iter().zip(casters).collect();
        let parts = map_each(&pieces, share, |&(first, casters)| {
            // Room for all of them: growing as they come copied them again.
            let mut kept: Vec<(u128, &Caster, bool)> = Vec::with_capacity(casters.len());
            let mut left_out = 0;
            for (at, caster) in casters.iter().enumerate() {
                let drawn = view.touches(caster.sphere).then(|| how(caster)).flatten();
                if let Some((mesh, material, fuller)) = drawn {
                    let moving = movers.move_it(caster, lamp);
                    let key = caster_order(moving, material, mesh, first + at as u32);
                    kept.push((key, caster, fuller));
                } else {
                    left_out += 1;
                }
            }
            (kept, left_out)
        });
        let mut left_out = 0;
        let mut order = Vec::with_capacity(parts.iter().map(|(kept, _)| kept.len()).sum());
        for (kept, left) in parts {
            left_out += left;
            order.extend(kept);
        }
        // Still casters first, and `None` (whole) first among each. Every
        // caster's key is its own, so the order is the same every frame.
        order.sort_unstable_by_key(|(key, _, _)| *key);
        let mut instances = Vec::with_capacity(order.len());
        let mut spheres = Vec::with_capacity(order.len());
        let mut groups: Vec<(CasterGroup, Range<u32>)> = Vec::new();
        let mut still_groups = 0;
        let mut last_kind = None;
        for (key, caster, fuller) in order {
            let copy = instances.len() as u32;
            instances.push(cast_by(caster.raw, fuller));
            spheres.push(caster.sphere);
            let kind = key >> ORDER_PLACE_BITS;
            match groups.last_mut() {
                Some((_, range)) if last_kind == Some(kind) => range.end = copy + 1,
                _ => {
                    // Kept above, so it's drawn.
                    let (mesh, material, _) = how(caster).expect("a kept caster is drawn");
                    groups.push(((mesh, material), copy..copy + 1));
                    if key >> 127 == 0 {
                        still_groups = groups.len();
                    }
                }
            }
            last_kind = Some(kind);
        }
        let bent = if lamp {
            Vec::new()
        } else {
            (movers.bent.iter())
                .filter(|area| view.touches(**area))
                .copied()
                .collect()
        };
        ViewCasters {
            instances: vec![instances],
            groups,
            still_groups,
            left_out,
            spheres,
            bent,
        }
    })
}

/// `raw`, a caster's instance, as a shadow view draws it: with how much
/// fuller its leaves are cast (1 when `fuller`, else 0) in its light's red,
/// which a shadow map has no use for (`fs_shadow_cut_out`).
///
/// A plant's simpler copies keep its crown's outline with fewer layers of
/// cards, so cut through their leaves' own outlines they let more light
/// through: a 20 m maple's own mesh shades 88% of its outline under the
/// sun, its first copy 68%, its second 40%. Cast with each leaf's outline
/// blurred and cut lower (`FULLER_TEXELS`, `FULLER_CUT` in shader.wgsl),
/// its first copy shades 89%, as dark as its own mesh, for a third of the
/// texels drawn (PR 1935, 2026-12-29).
pub(super) fn cast_by(mut raw: InstanceRaw, fuller: bool) -> InstanceRaw {
    raw.emissive_fade[0] = if fuller { 1.0 } else { 0.0 };
    raw
}

/// The bits of [`caster_order`]'s key below how a caster is drawn: its
/// place among the frame's casters (up to 134 million of them).
const ORDER_PLACE_BITS: u32 = 27;

/// What a shadow view sorts a caster by, as one number, so sorting
/// thousands compares little: whether it moves (last), the material it's
/// drawn through (`None`, whole, first), its mesh, then its place among
/// the frame's casters (`place`), which makes every key its own. Casters
/// with the same bits above [`ORDER_PLACE_BITS`] draw together.
fn caster_order(moving: bool, material: Option<u32>, mesh: MeshKey, place: u32) -> u128 {
    debug_assert!(place < 1 << ORDER_PLACE_BITS);
    // 33 bits: 0 for none, else one more than the material's index.
    let material = material.map_or(0, |material| u128::from(material) + 1);
    let (kind, custom) = match mesh {
        MeshKey::Block => (0u128, 0),
        MeshKey::Sphere => (1, 0),
        MeshKey::Cylinder => (2, 0),
        MeshKey::Wedge => (3, 0),
        MeshKey::CornerWedge => (4, 0),
        MeshKey::Custom(key) => (5, key),
    };
    u128::from(moving) << 127
        | material << 94
        | kind << 91
        | u128::from(custom) << ORDER_PLACE_BITS
        | u128::from(place & ((1 << ORDER_PLACE_BITS) - 1))
}

pub(super) fn post_uniform(post: &PostProcessing) -> PostUniform {
    let flag = |on: bool| if on { 1.0 } else { 0.0 };
    let exposure = if post.enabled && post.exposure.is_finite() {
        post.exposure.max(0.0)
    } else {
        1.0
    };
    PostUniform {
        values: [
            post.bloom_threshold.max(0.0),
            post.bloom_intensity.max(0.0),
            exposure,
            0.0,
        ],
        flags: [
            flag(post.enabled && post.bloom_enabled),
            flag(post.enabled),
            post.tone_mapping.index(),
            0.0,
        ],
        // No lens effects until `lens::add_lens` adds them.
        lens: [0.0, 0.0, 0.0, 1.0],
        vignette: [0.0; 4],
        vignette_color: [0.0; 4],
        flare: [0.0; 4],
        eye: [0.0; 4],
        balance: [1.0, 1.0, 1.0, 0.0],
    }
}

/// The shadow values for the shader (see [`FrameUniform`]).
pub(super) struct ShadowSetup {
    cascades: [Mat4; SHADOW_CASCADES],
    texels: [f32; 4],
    depths: [f32; 4],
    settings: [f32; 4],
}

/// Where each of `count` shadow cascades ends, in units from the camera
/// along the view. The ends are spread so each cascade reaches a few times
/// further than the one before (see [`CASCADE_SPLIT_BLEND`], and
/// [`HEADSET_CASCADE_SPLIT_BLEND`] for a `headset`), and the last ends at
/// `distance`. Entries past `count` are `distance` too.
pub(super) fn cascade_ends(distance: f32, count: usize, headset: bool) -> [f32; SHADOW_CASCADES] {
    let blend = if headset {
        HEADSET_CASCADE_SPLIT_BLEND
    } else {
        CASCADE_SPLIT_BLEND
    };
    // From 1 unit, not the near plane, or the first cascade would be tiny.
    let near = 1.0_f32.min(distance * 0.5);
    let count = count.clamp(1, SHADOW_CASCADES);
    std::array::from_fn(|index| {
        let fraction = ((index + 1) as f32 / count as f32).min(1.0);
        let even = near + (distance - near) * fraction;
        let growing = near * (distance / near).powf(fraction);
        even + (growing - even) * blend
    })
}

/// Where ray traced sun shadows stop being used whole and start blending
/// into the shadow maps, as a share of their reach (`sun_visibility` in
/// lighting.wgsl, `cell_sun_visibility` in volumetric_fog.wgsl).
pub(super) const RAY_SHADOW_BLEND_START: f32 = 0.85;

/// A cascade's view that covers nothing: every point lands past its far
/// depth, which every lookup of the maps skips.
const COVERS_NOTHING: Mat4 = Mat4::from_cols(
    glam::Vec4::ZERO,
    glam::Vec4::ZERO,
    glam::Vec4::ZERO,
    glam::Vec4::new(0.0, 0.0, 2.0, 1.0),
);

/// How many of the sun's nearest cascades this frame's ray traced shadows
/// make unneeded (0 without them): those whose whole slice of the view,
/// to its far corners, lies within the distance where the traced shadow
/// is used whole ([`RAY_SHADOW_BLEND_START`] of its reach). The last
/// cascade is always drawn. What still reads the maps there (light through
/// a leaf, see-through surfaces, the edges the traced mask leaves out, the
/// sky over a reflection) reads the next cascade, a coarser one.
/// `AXCENITY_NO_CASCADE_SKIP` draws them all, to compare.
pub(super) fn cascades_under_rays(
    list: &DrawList,
    graphics: &EffectiveGraphics,
    aspect: f32,
) -> usize {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_CASCADE_SKIP").is_some()) {
        return 0;
    }
    let (Some(rays), Some((settings, map))) = (
        super::ray_shadows::RayShadowPlan::of(list, graphics),
        shadows_drawn(list.shadows, graphics),
    ) else {
        return 0;
    };
    let cascades = map.cascades as usize;
    let distance = settings.distance.clamp(NEAR_PLANE * 4.0, FAR_PLANE);
    let (tan_half, aspect) = half_extent(list, aspect);
    // How much further a slice's far corner is than its far end.
    let corner = (1.0 + tan_half * tan_half * (1.0 + aspect * aspect)).sqrt();
    let whole = rays.reach * RAY_SHADOW_BLEND_START;
    cascade_ends(distance, cascades, graphics.headset)
        .into_iter()
        .take(cascades.saturating_sub(1))
        .take_while(|end| end * corner <= whole)
        .count()
}

/// The views of the sun's `cascades` (the frame's, as many as are drawn)
/// that the frame keeps items for: not the first `under_rays`
/// ([`cascades_under_rays`]), whose views cover nothing, and as a frustum
/// would take in the whole world (a plane with no direction rejects nothing
/// wide).
pub(super) fn cascade_views(
    cascades: &[[[f32; 4]; 4]],
    under_rays: usize,
) -> impl Iterator<Item = super::culling::Frustum> + '_ {
    cascades
        .iter()
        .skip(under_rays)
        .map(|matrix| super::culling::Frustum::of(Mat4::from_cols_array_2d(matrix)))
}

/// A sun cascade's place along the sun is snapped to steps of this much of
/// its sphere's radius ([`shadow_setup`]).
const DEPTH_STEP: f32 = 0.25;

/// The sun's views of the shadow cascades and the shadow values for the
/// shader. Each cascade covers one slice of the view, so the nearest
/// shadows get the most texels per unit and are the sharpest. The area of
/// each is a sphere around its slice, so turning the camera doesn't change
/// the map's scale, and its position is snapped to whole texels so shadow
/// edges don't shimmer as the camera moves. `drawn` is the shadows as
/// drawn and their map (see [`shadows_drawn`]), or `None` when they're off.
/// The first `under_rays` cascades ([`cascades_under_rays`]) cover nothing
/// and the first one drawn takes their slices too, from the camera on.
pub(super) fn shadow_setup(
    list: &DrawList,
    drawn: Option<(Shadows, ShadowMapSize)>,
    (sun_direction, aspect): (Vec3, f32),
    under_rays: usize,
    headset: bool,
) -> ShadowSetup {
    let mut setup = ShadowSetup {
        cascades: [Mat4::IDENTITY; SHADOW_CASCADES],
        texels: [1.0; 4],
        depths: [1.0; 4],
        settings: [0.0; 4],
    };
    let Some((settings, map)) = drawn else {
        return setup;
    };
    let cascades = map.cascades as usize;
    let camera = &list.camera;
    let forward = (camera.look_at - camera.position).normalize_or(Vec3::NEG_Z);
    let distance = settings.distance.clamp(NEAR_PLANE * 4.0, FAR_PLANE);
    let (tan_half, aspect) = half_extent(list, aspect);
    let k2 = tan_half * tan_half * (1.0 + aspect * aspect);

    // Looking from the sun toward the scene.
    let toward_sun = sun_direction;
    let up_hint = if toward_sun.y.abs() > 0.99 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let right = (-toward_sun).cross(up_hint).normalize();
    let up = right.cross(-toward_sun);

    let mut slice_near = NEAR_PLANE;
    let ends = cascade_ends(distance, cascades, headset);
    for (index, far) in ends.into_iter().take(cascades).enumerate() {
        if index < under_rays {
            setup.cascades[index] = COVERS_NOTHING;
            continue;
        }
        let (center, radius) = slice_sphere(slice_near, far, k2);
        let sphere_center = camera.position + forward * center;
        slice_near = far;

        let texel = 2.0 * radius / map.size as f32;
        let snap = |distance: f32| (distance / texel).round() * texel;
        // Along the sun too, in steps of a quarter of the sphere (ahead of
        // it, the range reaching one step further behind): a camera that
        // moves a little, a character's idle sway under a following one,
        // then keeps the same view, so a still cascade keeps its layer
        // (renderer/lamp_shadows.rs). Depth has no texels to shimmer.
        let step = (radius * DEPTH_STEP).max(f32::MIN_POSITIVE);
        let along = (sphere_center.dot(toward_sun) / step).ceil() * step;
        let snapped_center = right * snap(sphere_center.dot(right))
            + up * snap(sphere_center.dot(up))
            + toward_sun * along;

        let back = radius + SHADOW_CASTER_RANGE;
        let eye = snapped_center + toward_sun * back;
        let view = rh::view::look_at_mat4(eye, snapped_center, up);
        let (near, far_depth) = (0.1, back + radius + step);
        let projection =
            rh::proj::directx::orthographic(-radius, radius, -radius, radius, near, far_depth);
        setup.cascades[index] = projection * view;
        setup.texels[index] = texel;
        setup.depths[index] = far_depth - near;
    }
    let softness = if settings.softness.is_finite() {
        settings.softness.clamp(0.0, 1.0)
    } else {
        0.0
    };
    setup.settings = [
        1.0,
        softness * MAX_SUN_SIZE,
        cascades as f32,
        settings.distance,
    ];
    setup
}

/// The smallest sphere around the slice of a view between `near` and `far`
/// units along it: how far along the view its middle is, and its radius.
/// `k2` is the view's widening, `tan²(fov / 2) × (1 + aspect²)`.
pub(super) fn slice_sphere(near: f32, far: f32, k2: f32) -> (f32, f32) {
    let center = (0.5 * (far + near) * (1.0 + k2)).min(far);
    let radius = ((far - center).powi(2) + far * far * k2).sqrt().max(1.0);
    (center, radius)
}

/// Everything that can stand between the sun and what the camera sees
/// within `distance` units: the sun's view of a sphere around that much of
/// the camera's view, from as far back as a cascade's
/// ([`SHADOW_CASTER_RANGE`]). Ray traced shadows need it of a frame whose
/// shadow maps don't cover that distance: their rays leave the picture.
pub(super) fn sun_reach(list: &DrawList, distance: f32, aspect: f32) -> Mat4 {
    let camera = &list.camera;
    let forward = (camera.look_at - camera.position).normalize_or(Vec3::NEG_Z);
    let distance = distance.clamp(NEAR_PLANE * 4.0, FAR_PLANE);
    let (tan_half, aspect) = half_extent(list, aspect);
    let k2 = tan_half * tan_half * (1.0 + aspect * aspect);
    let (center, radius) = slice_sphere(NEAR_PLANE, distance, k2);
    let middle = camera.position + forward * center;
    let toward_sun = list.sun.direction.normalize_or(Vec3::Y);
    let up = if toward_sun.y.abs() > 0.99 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let back = radius + SHADOW_CASTER_RANGE;
    let view = rh::view::look_at_mat4(middle + toward_sun * back, middle, up);
    rh::proj::directx::orthographic(-radius, radius, -radius, radius, 0.1, back + radius) * view
}

/// What a frame's draws use, each thing once, so that the work per material
/// and per mesh follows how many there are and not how many draws share them.
pub(super) struct FrameUses<'a> {
    /// Every distinct material binding. The first is the plain one.
    pub(super) materials: Vec<MaterialKey>,
    /// Which of `materials` each draw is drawn with.
    pub(super) material_of: Vec<u32>,
    /// A draw using each of `materials`, the first one (0 for the plain
    /// material, which may have none).
    pub(super) first_draw: Vec<u32>,
    /// Every distinct mesh of a caller's the draws use, by address.
    pub(super) meshes: Vec<&'a Arc<dyn crate::MeshSource>>,
    /// Every distinct surface shader (by key) of the list's own draws'
    /// materials and of the groups' ([`Cluster::surface_shaders`], all of
    /// a group's whether or not each item is drawn): what the uploads
    /// prepare, without reading every draw's item again.
    pub(super) surface_shaders: Vec<&'a crate::SurfaceShader>,
}

impl<'a> FrameUses<'a> {
    /// Works out what `draws` use. The list's own items' draws come first
    /// and are shared among the CPU's threads; the draws of items in
    /// groups follow them, and take their material from their group's
    /// cluster (`clusters`, in [`Draw::cluster`]'s order), where it was
    /// worked out once. Either way a material's place in
    /// [`FrameUses::materials`] is where the draws first come to it.
    pub(super) fn of(draws: &'a [Draw<'_>], clusters: &[&'a Cluster]) -> Self {
        let own = draws.partition_point(|draw| draw.cluster == NO_CLUSTER);
        let (own_draws, clustered) = draws.split_at(own);
        // A part's materials, each once, with the first draw of the part
        // to use it.
        // A binding's key takes a few hundred nanoseconds to work out, so
        // even the few hundred own items of a world that keeps its plants
        // in groups are worth sharing (0.6 ms on one thread for Desert
        // Homestead's 1,659).
        let parts = map_heavy_parts(own_draws, (512, 128), |draws| {
            let mut distinct: Vec<(MaterialKey, u32, u64)> = Vec::new();
            let mut places = MaterialPlaces::default();
            let mut material_of = Vec::with_capacity(draws.len());
            let mut seen_meshes: FxHashSet<*const ()> = FxHashSet::default();
            let mut meshes = Vec::new();
            let mut last_arrays = LastArrays::default();
            let mut shaders: Vec<&'a crate::SurfaceShader> = Vec::new();
            for (at, draw) in draws.iter().enumerate() {
                if let Some(shader) = &draw.item.material.surface_shader {
                    shaders.push(shader);
                }
                let key = material_key_with(draw.item, &mut last_arrays);
                let digest = key_digest(&key);
                let index = places
                    .find(digest, &key, &distinct, |(key, ..)| key)
                    .unwrap_or_else(|| {
                        distinct.push((key, at as u32, digest));
                        places.note(digest, distinct.len() as u32 - 1)
                    });
                material_of.push(index);
                if let Some(source) = draw.source()
                    && seen_meshes.insert(Arc::as_ptr(source).cast())
                {
                    meshes.push(source);
                }
            }
            (draws.len() as u32, distinct, material_of, meshes, shaders)
        });
        let mut uses = Self {
            materials: vec![MaterialKey::default()],
            material_of: Vec::with_capacity(draws.len()),
            first_draw: vec![0],
            meshes: Vec::new(),
            surface_shaders: Vec::new(),
        };
        let mut seen_shaders: FxHashSet<u64> = FxHashSet::default();
        // Room for every part's materials at once (a terrain's pieces are
        // a material each): growing as they come moves them all again
        // each time.
        let most: usize = parts.iter().map(|(_, distinct, ..)| distinct.len()).sum();
        for (.., shaders) in &parts {
            uses.surface_shaders.extend(
                shaders
                    .iter()
                    .filter(|shader| seen_shaders.insert(shader.key())),
            );
        }
        for cluster in clusters {
            uses.surface_shaders.extend(
                cluster
                    .surface_shaders
                    .iter()
                    .filter(|shader| seen_shaders.insert(shader.key())),
            );
        }
        uses.materials.reserve(most);
        uses.first_draw.reserve(most);
        let mut places = MaterialPlaces::default();
        places.0.reserve(most + 1);
        places.note(key_digest(&MaterialKey::default()), 0);
        let mut seen_meshes: FxHashSet<*const ()> = FxHashSet::default();
        let mut start = 0;
        for (len, distinct, material_of, meshes, _) in parts {
            let remap: Vec<u32> = distinct
                .into_iter()
                .map(|(key, first, digest)| uses.place(&mut places, key, digest, start + first))
                .collect();
            uses.material_of
                .extend(material_of.into_iter().map(|index| remap[index as usize]));
            uses.meshes.extend(
                meshes
                    .into_iter()
                    .filter(|source| seen_meshes.insert(Arc::as_ptr(source).cast())),
            );
            start += len;
        }
        // The draws of items in groups, shared among the threads. A part
        // lists the materials it comes to, each once as (its cluster, its
        // place in the cluster's own, the first draw of the part to use
        // it), with each draw's place in that list, and the meshes it
        // comes to. A cluster's draws follow one another, so a part keeps
        // one cluster's places at a time (a cluster met again only lists
        // its materials again, which the joining below puts right).
        let parts = map_parts(clustered, |draws| {
            let mut found: Vec<(u32, u32, u32)> = Vec::new();
            let mut material_of = Vec::with_capacity(draws.len());
            let mut meshes = Vec::new();
            let mut seen_meshes: FxHashSet<*const ()> = FxHashSet::default();
            let mut current = u32::MAX;
            let mut places: Vec<u32> = Vec::new();
            for (at, draw) in draws.iter().enumerate() {
                let cluster = clusters[draw.cluster as usize];
                if draw.cluster != current {
                    current = draw.cluster;
                    places.clear();
                    places.resize(cluster.materials.len(), u32::MAX);
                }
                let local = cluster.material_of[draw.at as usize];
                let place = &mut places[local as usize];
                if *place == u32::MAX {
                    found.push((draw.cluster, local, at as u32));
                    *place = found.len() as u32 - 1;
                }
                material_of.push(*place);
                // A level of detail's mesh takes the item's own's place.
                let source = match (draw.lod, cluster.mesh_of[draw.at as usize]) {
                    (Some(lod), _) => Some(lod),
                    (None, BUILT_IN) => None,
                    (None, local) => Some(&cluster.meshes[local as usize]),
                };
                if let Some(source) = source
                    && seen_meshes.insert(Arc::as_ptr(source).cast())
                {
                    meshes.push(source);
                }
            }
            (draws.len(), found, material_of, meshes)
        });
        // Joined in order, so a material's place in the frame's is where
        // the draws first come to it, as it would be on one thread: the
        // order of draws with one mesh follows it, and with that order
        // which of two surfaces at one depth shows. Each cluster's
        // materials are looked up in the frame's once and remembered here.
        let first_of: Vec<usize> = clusters
            .iter()
            .scan(0, |next, cluster| {
                let first = *next;
                *next += cluster.materials.len();
                Some(first)
            })
            .collect();
        let known = clusters.iter().map(|c| c.materials.len()).sum();
        let mut in_frame = vec![u32::MAX; known];
        let mut start = own;
        for (len, found, material_of, meshes) in parts {
            let remap: Vec<u32> = found
                .into_iter()
                .map(|(cluster, local, first)| {
                    let index = &mut in_frame[first_of[cluster as usize] + local as usize];
                    if *index == u32::MAX {
                        let cluster = clusters[cluster as usize];
                        let key = cluster.materials[local as usize];
                        let digest = cluster.digests[local as usize];
                        let first = (start + first as usize) as u32;
                        *index = uses.place(&mut places, key, digest, first);
                    }
                    *index
                })
                .collect();
            uses.material_of
                .extend(material_of.into_iter().map(|index| remap[index as usize]));
            uses.meshes.extend(
                meshes
                    .into_iter()
                    .filter(|source| seen_meshes.insert(Arc::as_ptr(source).cast())),
            );
            start += len;
        }
        uses
    }
}

impl<'a> FrameUses<'a> {
    /// Adds the simpler copies (`MeshSource::lod`) of meshes `draws` draw
    /// to [`FrameUses::meshes`], so they're on the GPU for a shadow view
    /// that draws a caster at another level than the camera
    /// ([`FarCascadeLods`], which draws the camera's mesh until its copy is
    /// there). A frame takes one [`LOD_TURNS`]th of the list's own items and
    /// of the clusters (`turn`), so each mesh's copies are listed, and kept
    /// as drawn, every few frames at little cost; a copy listed twice is
    /// only looked up twice.
    pub(super) fn add_lods(&mut self, draws: &'a [Draw<'_>], clusters: &[&'a Cluster], turn: u64) {
        let mine = |index: usize| index as u64 % LOD_TURNS == turn % LOD_TURNS;
        let own = draws.partition_point(|draw| draw.cluster == NO_CLUSTER);
        let own_sources = draws[..own]
            .iter()
            .enumerate()
            .filter(|&(index, _)| mine(index))
            .filter_map(|(_, draw)| match &draw.item.shape {
                crate::Shape::Mesh(source) => Some(source),
                _ => None,
            });
        let cluster_sources = clusters
            .iter()
            .enumerate()
            .filter(|&(index, _)| mine(index))
            .flat_map(|(_, cluster)| cluster.meshes.iter());
        for source in own_sources.chain(cluster_sources) {
            self.meshes
                .extend((1..=source.lod_count()).filter_map(|level| source.lod(level)));
        }
    }
}

impl<'a> FrameUses<'a> {
    /// Adds the stand-ins (`MeshSource::stand_in`) of meshes `draws` draw
    /// to [`FrameUses::meshes`], so they're on the GPU for the farthest
    /// cascade and the ray traced scene, which use the mesh drawn until
    /// its stand-in is there. A frame takes one [`LOD_TURNS`]th of the
    /// list's own items and of the clusters (`turn`), as
    /// [`FrameUses::add_lods`] does.
    pub(super) fn add_stand_ins(
        &mut self,
        draws: &'a [Draw<'_>],
        clusters: &[&'a Cluster],
        turn: u64,
    ) {
        if super::types::stand_ins_off() {
            return;
        }
        let mine = |index: usize| index as u64 % LOD_TURNS == turn % LOD_TURNS;
        let own = draws.partition_point(|draw| draw.cluster == NO_CLUSTER);
        let own_sources = draws[..own]
            .iter()
            .enumerate()
            .filter(|&(index, _)| mine(index))
            .filter_map(|(_, draw)| match &draw.item.shape {
                crate::Shape::Mesh(source) => Some(source),
                _ => None,
            });
        let cluster_sources = clusters
            .iter()
            .enumerate()
            .filter(|&(index, _)| mine(index))
            .flat_map(|(_, cluster)| cluster.meshes.iter());
        for source in own_sources.chain(cluster_sources) {
            match source.stand_in() {
                crate::StandIn::Mesh(stand_in) | crate::StandIn::Covered(stand_in) => {
                    self.meshes.push(stand_in)
                }
                crate::StandIn::Own => {}
            }
        }
    }
}

/// How many frames [`FrameUses::add_lods`] takes to list every mesh's
/// simpler copies once.
const LOD_TURNS: u64 = 8;

impl FrameUses<'_> {
    /// Where `key` (whose digest is `digest`) is among the frame's
    /// materials, added as first used by draw `first` if it's new.
    fn place(
        &mut self,
        places: &mut MaterialPlaces,
        key: MaterialKey,
        digest: u64,
        first: u32,
    ) -> u32 {
        places
            .find(digest, &key, &self.materials, |key| key)
            .unwrap_or_else(|| {
                self.materials.push(key);
                self.first_draw.push(first);
                places.note(digest, self.materials.len() as u32 - 1)
            })
    }
}

/// A material key's digest, which [`MaterialPlaces`] finds it by.
pub(super) fn key_digest(key: &MaterialKey) -> u64 {
    use std::hash::BuildHasher;
    rustc_hash::FxBuildHasher.hash_one(key)
}

/// Where each distinct material key is in a list of them, by the key's
/// digest. A key is 480 bytes: a map of the keys themselves hashes and
/// moves that much for each one it takes in, and Desert Homestead's frame
/// has 1,500 (0.23 ms on the frame's thread; 0.05 this way, the digests
/// worked out on the threads that work out the keys).
#[derive(Default)]
struct MaterialPlaces(FxHashMap<u64, u32>);

impl MaterialPlaces {
    /// `key`'s place among `keys`, each of which was noted here with its
    /// digest and place, if it's one of them. `key_of` reads an entry's key.
    fn find<K>(
        &self,
        digest: u64,
        key: &MaterialKey,
        keys: &[K],
        key_of: impl Fn(&K) -> &MaterialKey,
    ) -> Option<u32> {
        match self.0.get(&digest) {
            Some(&at) if key_of(&keys[at as usize]) == key => Some(at),
            // Two keys with one digest: only the first is noted, so the
            // other is looked for among them all.
            Some(_) => keys
                .iter()
                .position(|other| key_of(other) == key)
                .map(|at| at as u32),
            None => None,
        }
    }

    /// Notes that the key with `digest` is at `at`, and returns `at`.
    fn note(&mut self, digest: u64, at: u32) -> u32 {
        self.0.entry(digest).or_insert(at);
        at
    }
}

/// What the sun's cascades need to draw casters at the level of detail
/// their size in each map calls for (`GraphicsSettings::shadow_lod`): every
/// caster in the farthest, a plant's in all of them.
pub(super) struct FarCascadeLods<'a> {
    /// The farthest cascade's index among the shadow views (none of them
    /// when there's only one cascade).
    pub(super) view: usize,
    /// How wide its map is, in units.
    pub(super) extent: f32,
    /// How wide each cascade's map is, in units, by its index (the
    /// farthest's too).
    pub(super) cascades: &'a [f32],
    /// Whether a mesh is on the GPU to draw with.
    pub(super) uploaded: &'a (dyn Fn(MeshKey) -> bool + Sync),
}

impl FarCascadeLods<'_> {
    /// The mesh `caster` is drawn with in cascade `view`, and whether it's
    /// its stand-in: the camera's, a simpler copy where its size in the map
    /// calls for one, or in the farthest cascade from `STAND_IN_LEVEL` its
    /// stand-in once that's on the GPU. `None` leaves it out (another
    /// mesh's stand-in covers it).
    ///
    /// A plant's leaves are cast by one of its simpler copies in every
    /// cascade, however big it is in the map ([`PLANT_SHADOW_LEVELS`]):
    /// those cover the same outline with fewer, bigger cards, and with their
    /// leaves cast fuller ([`cast_by`]) as dark a shadow, for a third or
    /// less of the texels drawn. A
    /// 20 m maple's own mesh has about 19 layers of cards under the sun
    /// where its first copy has 6 and its second 3, and twelve of them along
    /// a street spent 21 ms of a frame on shadows against 2.4 for main's
    /// 8 m maples (PR 1935, 2026-12-29).
    fn mesh(&self, caster: &Caster, view: usize) -> Option<(MeshKey, bool)> {
        let farthest = view == self.view;
        let extent = if farthest {
            self.extent
        } else if caster.plant {
            match self.cascades.get(view) {
                Some(&extent) => extent,
                None => return Some((caster.mesh, false)),
            }
        } else {
            return Some((caster.mesh, false));
        };
        let level = shadow_level(2.0 * caster.sphere.1 / extent);
        let least = if caster.plant {
            PLANT_SHADOW_LEVELS[view.min(1)]
        } else {
            0
        };
        let drawn = self.copy(caster, level.max(least));
        if !farthest {
            return Some((drawn, false));
        }
        let level = level.max(usize::from(caster.level));
        let mesh = caster
            .stand_in
            .mesh(level, drawn, |mesh| (self.uploaded)(mesh))?;
        Some((mesh, mesh != drawn))
    }

    /// The simplest of `caster`'s copies at or under `level` that the GPU
    /// has, or the camera's mesh when that's as simple.
    fn copy(&self, caster: &Caster, level: usize) -> MeshKey {
        if level <= usize::from(caster.level) {
            return caster.mesh;
        }
        // The simplest copy at or under that level that the GPU has.
        (usize::from(caster.level) + 1..=level)
            .rev()
            .filter_map(|level| caster.lods.get(level - 1).copied().flatten())
            .find(|&mesh| (self.uploaded)(mesh))
            .unwrap_or(caster.mesh)
    }
}

/// The simplest level of detail a plant's leaves are cast with in the
/// sun's nearest cascade, and in the rest ([`FarCascadeLods::mesh`]):
/// never its own mesh. Its first copy in the nearest, where the ground
/// under the tree you stand by is: its second's shadow has holes there.
/// Its second past it: a shadow map's cost is about the area of leaf cards
/// drawn, and a big tree's second copy, its cards grown to cover for the
/// clusters it leaves out (`LodDetail::growth`, the Maple's 2.6), casts as
/// dark a shadow fuller for three quarters of the first's card area. With
/// its first in every cascade, twelve 21 m maples along a street spent
/// 6.5 ms of a frame on shadows, about 2 in each of the three nearest
/// cascades, against 2.4 for main's 8 m ones (PR 1935, 2026-12-30).
pub(super) const PLANT_SHADOW_LEVELS: [usize; 2] = [1, 2];

/// The level of detail an item `size` across, as a fraction of a shadow
/// map's width, is drawn with there: as the camera picks it by the share
/// of the screen's height (`lod::LOD_SCREEN_SIZES`).
pub(super) fn shadow_level(size: f32) -> usize {
    super::lod::LOD_SCREEN_SIZES
        .iter()
        .filter(|&&threshold| size < threshold)
        .count()
}

/// A solid item that casts a shadow, whether or not the camera sees it.
#[derive(Clone, Copy)]
pub(super) struct Caster {
    /// Its item's ID ([`DrawItem::id`], 0 for none).
    pub(super) id: u64,
    pub(super) mesh: MeshKey,
    /// The level of detail it's drawn with in the camera's view (0 for its
    /// own mesh), and its mesh's simpler copies (`MeshSource::lod`), for
    /// the farthest cascade to draw it at the level its size in that
    /// shadow map calls for ([`shadow_level`]).
    pub(super) level: u8,
    pub(super) lods: [Option<MeshKey>; 2],
    /// A plant (a mesh that sways by its corners, `MeshSource::foliage`):
    /// cast at one of its simpler copies in every cascade.
    pub(super) plant: bool,
    /// What casts in its place in the farthest cascade from
    /// `STAND_IN_LEVEL` ([`FarCascadeLods::mesh`]).
    pub(super) stand_in: StandInKey,
    /// A cut-out's material: its shadow is drawn through its texture's
    /// holes (`fs_shadow_cut_out`). `None` casts the whole mesh.
    pub(super) cut_out: Option<CutOutCaster>,
    /// Its full mesh, when that has clusters (`MeshSource::clusters`): a
    /// view whose device draws them casts it as its own cut of them
    /// (renderer/virtual_geometry.rs) in place of a level of detail.
    pub(super) clusters: Option<MeshKey>,
    pub(super) sphere: Sphere,
    pub(super) raw: InstanceRaw,
}

/// A caster whose shadow is drawn through its texture's holes, or with a
/// share of it left out (`InstanceRaw::emissive_fade`'s last value, which a
/// caster's copy holds [`Draw::shadow`] in).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct CutOutCaster {
    /// Its material, as its index in the frame's [`FrameUses::materials`],
    /// or [`CutOutCaster::NO_HOLES`].
    pub(super) material: u32,
    /// A hair card, or a caster near the end of its shadow's reach: drawn
    /// this way in every one of the sun's cascades, not only the nearest
    /// ([`cut_out_cascades`]).
    pub(super) every_cascade: bool,
}

impl CutOutCaster {
    /// The material of a caster with no holes of its own, drawn this way
    /// only to leave a share of its shadow out: no frame has this many
    /// materials, so the shadow pass binds the plain one.
    pub(super) const NO_HOLES: u32 = u32::MAX;
}

/// Which casters a shadow view draws together: one mesh, and for a
/// caster that view draws through its holes, its material
/// ([`CutOutCaster::material`]); `None` casts the whole mesh.
pub(super) type CasterGroup = (MeshKey, Option<u32>);

/// What a frame draws (see [`plan_draws`]).
#[derive(Default)]
pub(super) struct DrawPlan {
    /// The scene pass's instances, in pieces (each thread's share, in
    /// order). Shadow views copy theirs after these.
    pub(super) instances: Vec<Vec<InstanceRaw>>,
    /// The scene pass's batches: the items in the camera's view.
    pub(super) batches: Vec<Batch>,
    /// Every solid item that casts a shadow, in view or not, grouped by
    /// mesh: one out of view can still shadow what's in it. In pieces, as
    /// `instances` are.
    pub(super) casters: Vec<Vec<Caster>>,
    /// Items outside the camera's view.
    pub(super) culled: u32,
    /// Every drawn skin's joints, each skin's after the one before.
    pub(super) joints: Vec<JointRaw>,
    /// Where each drawn skin's joints start in `joints`, by the skin's
    /// address: items posed alike share them.
    pub(super) skins: HashMap<*const Skin, u32>,
    /// Each (skin, mesh) pair the plan's instances and casters are posed
    /// as (CO8, `posing.rs`). Until the frame knows which it poses and
    /// where, an instance or caster of one holds `[its index here,
    /// PENDING]` as its `skin`.
    pub(super) posed: Vec<PoseUse>,
    /// Items in view with levels of detail, by level (see
    /// [`RenderStats::lod_items`](crate::RenderStats::lod_items)).
    pub(super) lod_items: [u32; crate::LOD_LEVELS],
    /// Which of the frame's draws the camera sees, by the draw's index:
    /// the others are planned only as shadow casters.
    pub(super) in_view: Vec<bool>,
    /// The draw each of the scene pass's instances is of, by the
    /// instance's place in the instance buffer (the capture's labels).
    pub(super) instance_draws: Vec<u32>,
    /// The items in view that blend into the terrain they stand in, and
    /// the terrain chunks in view they can blend into
    /// (renderer/terrain_blend.rs).
    pub(super) terrain_blends: (Vec<BlendItem>, Vec<GroundChunk>),
    /// The terrain chunks in view, which the measuring grid is drawn on
    /// again (renderer/grid.rs).
    pub(super) terrain_meshes: Vec<GridMesh>,
}

/// Puts the `draws` (`list`'s items at their levels of detail, see
/// [`LodStates::resolve`](super::lod::LodStates::resolve)) that `view` can
/// see in drawing order and groups them into batches, and lists the shadow
/// casters for the shadow views to pick from.
///
/// Solid items come first, grouped by mesh, texture and sidedness. See-through items come last,
/// farthest from the camera first, so each one blends over what's behind it.
/// They're sorted by their centers, so two that overlap can still blend in the
/// wrong order; that's the usual trade-off for this simple approach.
///
/// An item is culled when its bounding sphere is wholly outside `view`.
/// `bounds` gives each shape's box in its own space, posed by the item's
/// skin if it has one: the unit cube for the built-in shapes, its corners'
/// box for a caller's mesh. Each item's sphere and whether it was drawn go
/// in `seen`, if given.
pub(super) fn plan_draws(
    list: &DrawList,
    draws: &[Draw],
    uses: &FrameUses,
    view: &Frustum,
    bounds: impl Fn(MeshKey, Option<&Skin>) -> Bounds + Sync,
    seen: Option<&mut Vec<CullingBounds>>,
) -> DrawPlan {
    debug_assert_eq!(draws.len(), uses.material_of.len());
    // Each draw's sort key, worked out once: its mesh, its material as an
    // index among the frame's distinct materials (the plain one is 0), and
    // its pipeline. A material key is hundreds of bytes, so the sort
    // compares these instead.
    let keys = map_indexes(draws.len(), |index| draw_key(list, draws, uses, index));
    let water = |index: u32| draws[index as usize].item.material.water.is_some();
    let mut solid: Vec<u32> = Vec::with_capacity(keys.len());
    let mut transparent: Vec<(SortKey, u32)> = Vec::new();
    for (index, &(key, class)) in keys.iter().enumerate() {
        match class {
            DrawClass::Solid => solid.push(index as u32),
            DrawClass::SeeThrough => transparent.push((key, index as u32)),
            DrawClass::Unseen => {}
        }
    }

    // By key then index, which keeps the draws' order where keys are equal.
    let opaque = sorted_draws(&solid, |index| keys[index as usize].0, uses);
    let distance = |index: u32| {
        draws[index as usize]
            .item
            .transform
            .w_axis
            .truncate()
            .distance_squared(list.camera.position)
    };
    // `total_cmp` orders floats even when one is NaN, so sorting can't panic.
    transparent.sort_by(|(_, a), (_, b)| {
        water(*b)
            .cmp(&water(*a))
            .then_with(|| distance(*b).total_cmp(&distance(*a)))
    });

    let ordered: Vec<(SortKey, u32, bool)> = opaque
        .into_iter()
        .map(|(key, index)| (key, index, false))
        .chain(
            transparent
                .into_iter()
                .map(|(key, index)| (key, index, true)),
        )
        .collect();
    let keep_seen = seen.is_some();
    // Only while the occlusion probe measures (`occlusion_probe.rs`).
    let occluders = super::occlusion_probe::image();
    let parts = map_parts(&ordered, |part| {
        plan_part(
            part,
            draws,
            uses,
            view,
            occluders.as_deref(),
            &bounds,
            (keep_seen, true),
        )
    });
    if occluders.is_some() {
        super::occlusion_probe::count(parts.iter().map(|part| part.hidden).sum());
    }
    join_plan(parts, seen, draws.len())
}

/// A draw's sort key (see [`plan_draws`]) and where it goes.
fn draw_key(
    list: &DrawList,
    draws: &[Draw],
    uses: &FrameUses,
    index: usize,
) -> (SortKey, DrawClass) {
    let draw = &draws[index];
    let material = &draw.item.material;
    let part = drawn_part(draw.item);
    let shader = shader_key(draw.item);
    let cut_out = material.alpha_cutoff > 0.0;
    // Fading changes the shader a solid item is lit by only for the
    // standard material's, with no holes (`Batch::fading`).
    let whole = !cut_out
        && shader.is_none()
        && part != DrawnPart::Terrain
        && material.opacity >= 1.0
        && material.water.is_none()
        && draw.item.decal_role != DecalRole::Decal;
    let fading = whole && draw.fade != OPAQUE;
    let key = SortKey {
        band: distance_band(draw.item.transform.w_axis.truncate(), list.camera.position),
        part,
        pipeline: pipeline_rank(shader, material.double_sided, cut_out, fading),
        mesh: draw.mesh(),
        material: uses.material_of[index],
        shader,
        double_sided: material.double_sided,
        casts_shadow: draw.casts_shadow,
        cut_out,
    };
    // Water is drawn with the see-through items, before them (see
    // renderer/water.rs), and a Part's Decal is blended by its
    // texture's alpha even when solid. Worked out here, on the threads,
    // so the split below reads no item.
    // A wire too, which is blended by how much of its pixel it covers far
    // away (shader.wgsl's `main_pixel`).
    let see_through = material.opacity < 1.0
        || material.water.is_some()
        || draw.item.decal_role == DecalRole::Decal
        || is_wire(material);
    let class = match (material.opacity > 0.0, see_through) {
        (false, _) => DrawClass::Unseen,
        (true, true) => DrawClass::SeeThrough,
        (true, false) => DrawClass::Solid,
    };
    (key, class)
}

/// The solid draws `wanted` (indices into `draws`), in the order
/// [`plan_draws`] draws solid items, for [`plan_view`]: what a view other
/// than the camera's draws (the camera's reflection probe, RP5). Draws that
/// aren't solid are left out.
pub(super) fn order_solid(
    list: &DrawList,
    draws: &[Draw],
    uses: &FrameUses,
    wanted: &[u32],
) -> SolidOrder {
    let solid: Vec<(u32, SortKey)> = wanted
        .iter()
        .filter_map(|&index| match draw_key(list, draws, uses, index as usize) {
            (key, DrawClass::Solid) => Some((index, key)),
            _ => None,
        })
        .collect();
    let keys: FxHashMap<u32, SortKey> = solid.iter().copied().collect();
    let indices: Vec<u32> = solid.iter().map(|&(index, _)| index).collect();
    SolidOrder(
        sorted_draws(&indices, |index| keys[&index], uses)
            .into_iter()
            .map(|(key, index)| (key, index, false))
            .collect(),
    )
}

/// Solid draws in their order, from [`order_solid`].
pub(super) struct SolidOrder(Vec<(SortKey, u32, bool)>);

/// The instances and batches of the `ordered` draws (from [`order_solid`])
/// that `view` touches, with no shadow casters, skins or seen bounds.
pub(super) fn plan_view(
    ordered: &SolidOrder,
    draws: &[Draw],
    uses: &FrameUses,
    view: &Frustum,
    bounds: impl Fn(MeshKey, Option<&Skin>) -> Bounds + Sync,
) -> DrawPlan {
    let parts = map_parts(&ordered.0, |part| {
        plan_part(part, draws, uses, view, None, &bounds, (false, false))
    });
    join_plan(parts, None, draws.len())
}

/// Where a draw goes in [`plan_draws`]: with the solid items, with the
/// see-through ones, or nowhere (fully transparent).
#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawClass {
    Solid,
    SeeThrough,
    Unseen,
}

/// The draws `indices`, each with its key (`key_of`), sorted by key and
/// then index, as `sort_unstable` would sort them. Where every key fits,
/// they are sorted as numbers ([`packed_key`]), on the threads, and the
/// keys looked up again after: sorting whole [`SortKey`]s, splitting them
/// off on one thread and copying them was 2.2 ms of Overgrown Street's
/// frame for its 124,000 draws.
fn sorted_draws(
    indices: &[u32],
    key_of: impl Fn(u32) -> SortKey + Sync,
    uses: &FrameUses,
) -> Vec<(SortKey, u32)> {
    // Each mesh by its place among the frame's meshes, in `MeshKey`'s order.
    let mut meshes: Vec<MeshKey> = [
        MeshKey::Block,
        MeshKey::Sphere,
        MeshKey::Cylinder,
        MeshKey::Wedge,
        MeshKey::CornerWedge,
    ]
    .into_iter()
    .chain(
        uses.meshes
            .iter()
            .map(|source| MeshKey::Custom(source.key())),
    )
    .collect();
    meshes.sort_unstable();
    meshes.dedup();
    let packed = map_parts(indices, |part| {
        part.iter()
            .map(|&index| packed_key(&key_of(index), index, &meshes))
            .collect::<Option<Vec<u128>>>()
    });
    match packed.into_iter().collect::<Option<Vec<Vec<u128>>>>() {
        Some(parts) => {
            let mut packed: Vec<u128> = parts.into_iter().flatten().collect();
            sort_unstable(&mut packed);
            map_parts(&packed, |part| {
                part.iter()
                    .map(|&packed| {
                        let index = packed as u32;
                        (key_of(index), index)
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect()
        }
        None => {
            let mut keyed: Vec<(SortKey, u32)> = indices
                .iter()
                .map(|&index| (key_of(index), index))
                .collect();
            sort_unstable(&mut keyed);
            keyed
        }
    }
}

/// `key` and `index` as one number that sorts as they do (key, then
/// index), or `None` where a part doesn't fit or a surface shader is in it:
/// 8 bits of band, 4 of part, 31 of pipeline, 20 of the mesh's place in
/// `meshes`, 20 of material, 3 of flags and 32 of index.
fn packed_key(key: &SortKey, index: u32, meshes: &[MeshKey]) -> Option<u128> {
    if key.shader.is_some() || key.pipeline >= 1 << 31 || key.material >= 1 << 20 {
        return None;
    }
    let mesh = meshes.binary_search(&key.mesh).ok()? as u128;
    if mesh >= 1 << 20 {
        return None;
    }
    let part = key.part as u128;
    debug_assert!(part < 16);
    let flags = u128::from(key.double_sided) << 2
        | u128::from(key.casts_shadow) << 1
        | u128::from(key.cut_out);
    Some(
        u128::from(key.band) << 120
            | part << 116
            | u128::from(key.pipeline) << 85
            | mesh << 65
            | u128::from(key.material) << 45
            | flags << 42
            | u128::from(index),
    )
}

/// What makes two draws one batch.
type BatchKind = (SortKey, bool, bool, bool);

/// One (skin, mesh) pair a plan poses: the first draw (index into the
/// frame's draws) it was seen on, its mesh, and where its skin's joints
/// start in [`DrawPlan::joints`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PoseUse {
    pub(super) draw: u32,
    pub(super) mesh: MeshKey,
    pub(super) joints: u32,
}

/// A skin's joints wanted by an instance or caster of a [`PlanPart`], each
/// counted from the part's start, drawn with `mesh` by draw `draw`.
struct SkinUse<'a> {
    skin: &'a Skin,
    mesh: MeshKey,
    draw: u32,
    instance: Option<u32>,
    caster: Option<u32>,
}

/// One thread's share of [`plan_draws`], with its instances and casters
/// counted from its own start.
#[derive(Default)]
struct PlanPart<'a> {
    instances: Vec<InstanceRaw>,
    batches: Vec<(BatchKind, Batch)>,
    casters: Vec<Caster>,
    culled: u32,
    /// Of `culled`, those the occlusion probe hid.
    hidden: u32,
    lod_items: [u32; crate::LOD_LEVELS],
    seen: Vec<CullingBounds>,
    skins: Vec<SkinUse<'a>>,
    /// The draws the camera sees, by index.
    in_view: Vec<u32>,
    /// As [`DrawPlan::terrain_blends`], the items' instances counted from
    /// the share's own start.
    blends: Vec<BlendItem>,
    grounds: Vec<GroundChunk>,
    /// As [`DrawPlan::terrain_meshes`], counted from the share's start.
    terrain_meshes: Vec<GridMesh>,
}

/// Plans the draws `ordered` picks, in that order.
fn plan_part<'a>(
    ordered: &[(SortKey, u32, bool)],
    draws: &[Draw<'a>],
    uses: &FrameUses,
    view: &Frustum,
    occluders: Option<&super::occlusion_probe::DepthImage>,
    bounds: &(impl Fn(MeshKey, Option<&Skin>) -> Bounds + Sync),
    (keep_seen, casters): (bool, bool),
) -> PlanPart<'a> {
    // Room for every draw as an instance and a caster: growing them as
    // they came copied each again (most of a share's are one or the other).
    let mut part = PlanPart {
        instances: Vec::with_capacity(ordered.len()),
        casters: Vec::with_capacity(ordered.len()),
        in_view: Vec::with_capacity(ordered.len()),
        ..PlanPart::default()
    };
    // Items sharing a mesh are next to each other, so its bounds are looked
    // up once per run of them (unless a skin moves them).
    let mut last_bounds: Option<(MeshKey, Bounds)> = None;
    let mut colors = LinearColors::default();
    // The last batch's key and kind, to add to it without comparing the
    // batch's material key.
    let mut last_batch: Option<BatchKind> = None;
    for &(key, at, transparent) in ordered {
        let draw = &draws[at as usize];
        let mesh = key.mesh;
        let item = draw.item;
        let skin = item.skin.as_deref();
        let shape_bounds = match (last_bounds, skin) {
            (_, Some(skin)) => bounds(mesh, Some(skin)),
            (Some((last, bounds)), None) if last == mesh => bounds,
            (_, None) => {
                let bounds = bounds(mesh, None);
                last_bounds = Some((mesh, bounds));
                bounds
            }
        };
        let (center, radius) = shape_bounds.sphere(item.transform);
        // A swaying plant reaches past where it rests.
        let sphere = (center, radius + item.sway.map_or(0.0, |sway| sway.reach()));
        // One drawn only into shadows is planned as a caster alone
        // (`DrawList::shadow_only`).
        let mut visible = draw.seen && view.touches(sphere);
        if visible && occluders.is_some_and(|depth| depth.hides(sphere)) {
            visible = false;
            part.hidden += 1;
        }
        if keep_seen {
            part.seen.push(CullingBounds {
                center: sphere.0,
                radius: sphere.1,
                drawn: visible,
            });
        }
        // A wire is drawn with the see-through items but casts its shadow
        // as a solid item does.
        let caster = casters && (!transparent || is_wire(&item.material)) && draw.casts_shadow;
        if !visible {
            part.culled += 1;
            if !caster {
                continue;
            }
        }
        let Some(mut raw) = instance_raw_with(item, &mut colors) else {
            continue;
        };
        // A cut-out (no surface shader, terrain or water) casts its shadow
        // through its texture's holes: a plant's leaves and a head's
        // strands, not their cards (`cut_outs_cast_whole` has what that
        // costs, and the switch back). One whose texture is tiled by its
        // size (`uv_tile`) casts its whole mesh: `vs_shadow_cut_out` reads
        // the mesh's own coordinates, so its holes would fall at the wrong
        // scale (as `ray_cut_outs` leaves tiled items out).
        let tiled = item.uv_tile.is_finite() && item.uv_tile > 0.0;
        let hair = matches!(item.material.shading, Shading::Hair(_));
        let cut_out = (key.cut_out
            && (hair || !cut_outs_cast_whole())
            && !tiled
            && key.shader.is_none()
            && item.material.terrain.is_none()
            && item.material.water.is_none())
        .then_some(CutOutCaster {
            material: key.material,
            every_cascade: hair,
        });
        // Near the end of its shadow's reach a caster casts a share of its
        // shadow (`Draw::shadow`): the cut-out pipeline leaves the rest
        // out, dithered, whether or not it has holes of its own.
        let thinning = draw.shadow < 1.0;
        let cut_out = match cut_out {
            Some(cut_out) => Some(CutOutCaster {
                every_cascade: cut_out.every_cascade || thinning,
                ..cut_out
            }),
            None => thinning.then_some(CutOutCaster {
                material: CutOutCaster::NO_HOLES,
                every_cascade: true,
            }),
        };
        let caster_at = caster.then(|| {
            let mut raw = raw;
            raw.emissive_fade[3] = draw.shadow;
            part.casters.push(Caster {
                id: item.id,
                mesh,
                level: draw.level.unwrap_or(0) as u8,
                lods: caster_lods(item),
                plant: matches!(&item.shape, crate::Shape::Mesh(source) if !source.foliage().is_empty()),
                stand_in: StandInKey::of(&item.shape),
                cut_out,
                clusters: match &item.shape {
                    crate::Shape::Mesh(source) if source.clusters().is_some() => {
                        Some(MeshKey::Custom(source.key()))
                    }
                    _ => None,
                },
                sphere,
                raw,
            });
            (part.casters.len() - 1) as u32
        });
        raw.emissive_fade[3] = draw.fade;
        let mut instance_at = None;
        if visible {
            // The copy fading out of a switch isn't counted.
            if let Some(level) = draw.level
                && draw.fade <= OPAQUE
            {
                part.lod_items[level] += 1;
            }
            let index = part.instances.len() as u32;
            instance_at = Some(index);
            part.instances.push(raw);
            part.in_view.push(at);
            if !transparent
                && item
                    .material
                    .terrain
                    .as_ref()
                    .is_some_and(|terrain| !terrain.layers.on_mesh)
            {
                part.terrain_meshes.push(GridMesh {
                    instance: index,
                    mesh,
                });
            }
            if let Some(ground) = item
                .material
                .terrain
                .as_ref()
                .filter(|terrain| !terrain.layers.on_mesh)
                .and_then(|terrain| terrain.ground.clone())
            {
                part.grounds.push(GroundChunk {
                    terrain: uses.materials[key.material as usize].terrain,
                    ground,
                });
            } else if blends_into_terrain(item, transparent, key.shader.is_some()) {
                part.blends.push(BlendItem {
                    instance: index,
                    mesh,
                    center: sphere.0,
                    radius: sphere.1,
                    height: item.material.terrain_blend,
                });
            }
            let water = item.material.water.is_some();
            let outline = !transparent && outline_uniform(&item.material)[3] > 0.0;
            // A solid item of the standard material with no holes, of
            // which only some pixels are drawn.
            let fading = draw.fade != OPAQUE
                && !transparent
                && !water
                && !key.cut_out
                && key.shader.is_none()
                && key.part != DrawnPart::Terrain;
            let kind = (key, transparent, water, outline);
            match part.batches.last_mut() {
                Some((_, last)) if last_batch == Some(kind) => {
                    last.instances.end = index + 1;
                    last.fading |= fading;
                }
                _ => {
                    last_batch = Some(kind);
                    part.batches.push((
                        kind,
                        Batch {
                            mesh,
                            material: uses.materials[key.material as usize],
                            transparent,
                            double_sided: key.double_sided,
                            casts_shadow: key.casts_shadow,
                            shader: key.shader,
                            water,
                            outline,
                            // A surface shader or terrain decides its own
                            // holes, and water isn't drawn with depth.
                            prefilled: key.cut_out
                                && !transparent
                                && !water
                                && key.shader.is_none()
                                && item.material.terrain.is_none(),
                            fading,
                            part: key.part,
                            instances: index..index + 1,
                            virtual_draws: None,
                        },
                    ));
                }
            }
        }
        if let Some(skin) = skin {
            part.skins.push(SkinUse {
                skin,
                mesh,
                draw: at,
                instance: instance_at,
                caster: caster_at,
            });
        }
    }
    part
}

/// Whether `item` (`transparent` or not, drawn by a surface shader or
/// not) is drawn blended into the terrain it stands in: a still, unposed,
/// solid item of the standard material with a blend height, whose corners
/// `vs_terrain_blend` places as `vs_main` does. Not water, terrain, or a
/// mesh drawn by its clusters, whose whole mesh may not be on the GPU.
fn blends_into_terrain(item: &DrawItem, transparent: bool, shaded: bool) -> bool {
    let clustered =
        matches!(&item.shape, crate::Shape::Mesh(source) if source.clusters().is_some());
    item.material.terrain_blend > 0.0
        && !transparent
        && !shaded
        && item.material.terrain.is_none()
        && item.material.water.is_none()
        && item.skin.is_none()
        && item.sway.is_none()
        && item.decal_role != DecalRole::Decal
        && !clustered
}

/// A caster's own mesh's two simpler copies (`Caster::lods`).
fn caster_lods(item: &DrawItem) -> [Option<MeshKey>; 2] {
    match &item.shape {
        crate::Shape::Mesh(source) => [1, 2].map(|level| {
            (level <= source.lod_count())
                .then(|| source.lod(level))
                .flatten()
                .map(|lod| MeshKey::Custom(lod.key()))
        }),
        _ => [None; 2],
    }
}

/// Puts `parts` together, in order: a batch cut in two by where a share of
/// the work ended is made whole, each skin's joints are added once, and
/// each (skin, mesh) pair is listed once.
fn join_plan(
    parts: Vec<PlanPart>,
    seen: Option<&mut Vec<CullingBounds>>,
    draws: usize,
) -> DrawPlan {
    let mut plan = DrawPlan {
        in_view: vec![false; draws],
        ..DrawPlan::default()
    };
    let mut first_instance = 0;
    let mut last_kind: Option<BatchKind> = None;
    // Where each skin's joints start, by the skin's address: items posed
    // alike share one.
    let mut skins: HashMap<*const Skin, u32> = HashMap::new();
    let mut pairs: HashMap<(*const Skin, MeshKey), u32> = HashMap::new();
    let mut seen = seen;
    for mut part in parts {
        plan.culled += part.culled;
        plan.instance_draws.extend(&part.in_view);
        for draw in part.in_view {
            plan.in_view[draw as usize] = true;
        }
        for (level, count) in part.lod_items.into_iter().enumerate() {
            plan.lod_items[level] += count;
        }
        if let Some(seen) = seen.as_deref_mut() {
            seen.append(&mut part.seen);
        }
        plan.terrain_blends
            .0
            .extend(part.blends.into_iter().map(|blend| BlendItem {
                instance: blend.instance + first_instance,
                ..blend
            }));
        plan.terrain_blends.1.append(&mut part.grounds);
        plan.terrain_meshes
            .extend(part.terrain_meshes.into_iter().map(|draw| GridMesh {
                instance: draw.instance + first_instance,
                ..draw
            }));
        for (kind, mut batch) in part.batches {
            batch.instances =
                batch.instances.start + first_instance..batch.instances.end + first_instance;
            match plan.batches.last_mut() {
                Some(last) if last_kind == Some(kind) => {
                    last.instances.end = batch.instances.end;
                    last.fading |= batch.fading;
                }
                _ => {
                    last_kind = Some(kind);
                    plan.batches.push(batch);
                }
            }
        }
        for used in part.skins {
            let joints = &mut plan.joints;
            let first = *skins
                .entry(std::ptr::from_ref(used.skin))
                .or_insert_with(|| {
                    let first = joints.len() as u32;
                    joints.extend(JointRaw::of(used.skin));
                    first
                });
            let posed = &mut plan.posed;
            let pair = *pairs
                .entry((std::ptr::from_ref(used.skin), used.mesh))
                .or_insert_with(|| {
                    posed.push(PoseUse {
                        draw: used.draw,
                        mesh: used.mesh,
                        joints: first,
                    });
                    posed.len() as u32 - 1
                });
            let skin = [pair, PENDING];
            if let Some(at) = used.instance {
                part.instances[at as usize].skin = skin;
            }
            if let Some(at) = used.caster {
                part.casters[at as usize].raw.skin = skin;
            }
        }
        first_instance += part.instances.len() as u32;
        plan.instances.push(part.instances);
        plan.casters.push(part.casters);
    }
    plan.skins = skins;
    plan
}

/// What a draw is sorted and batched by: draws with equal keys draw as one
/// batch. Small, so sorting thousands of them compares little.
///
/// The fields are in the order they sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SortKey {
    /// Drawn nearest first: what's hidden behind near items never reaches
    /// the (costly) surface shader. Equal distances batch together.
    band: u8,
    /// Within a band: items, then what's scattered over the terrain, then
    /// the terrain under them all, whose surface costs the most. It also
    /// keeps each kind's draws together, so the GPU's time can be taken by
    /// what is drawn with a stamp where the kind changes.
    part: DrawnPart,
    /// Which pipeline it is drawn with, ahead of its mesh and material
    /// ([`pipeline_rank`]); 0 while the old order is asked for.
    pipeline: u32,
    mesh: MeshKey,
    /// Its material's index among the frame's distinct material keys.
    material: u32,
    /// Its surface shader's key, or `None` for the standard material.
    shader: Option<u64>,
    double_sided: bool,
    casts_shadow: bool,
    /// Whether it has holes by its texture's alpha.
    cut_out: bool,
}

/// Where a draw's pipeline puts it among the draws of its distance band
/// and part: draws of one pipeline get one rank, so they are drawn
/// together, whatever their mesh. A change of pipeline between two small
/// draws costs the GPU more than the draws themselves, and a change of
/// mesh or material costs little: with plants of different pipelines
/// alternating mesh by mesh, a quarter to half a millisecond of Desert
/// Homestead's scene pass (`docs/rendering/performance.md`).
///
/// It changes which of two surfaces shows where both land on exactly the
/// same depth value (far foliage, where a step of the depth buffer is a
/// unit or more): single pixels, a few hundred to a few thousand of a
/// 1920 × 1080 frame of that scene against sorting by mesh first, which
/// the owner looked at and took (2026-11-26). `AXCENITY_PIPELINE_ORDER=0`
/// puts the old order back, to compare: every draw's rank is 0 then and
/// they sort by mesh first.
///
/// Two surface shaders can share a rank (it keeps 28 bits of their key),
/// which only lets their draws mix: the key's other fields still tell
/// them apart.
fn pipeline_rank(shader: Option<u64>, double_sided: bool, cut_out: bool, fading: bool) -> u32 {
    static BY_MESH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *BY_MESH
        .get_or_init(|| std::env::var_os("AXCENITY_PIPELINE_ORDER").is_some_and(|v| v == "0"))
    {
        return 0;
    }
    let shader = shader.map_or(0, |key| (key as u32 & 0x0fff_ffff) + 1);
    shader << 3 | u32::from(fading) << 2 | u32::from(cut_out) << 1 | u32::from(double_sided)
}

/// Whether cut-outs other than hair cards cast their whole mesh in the
/// shadow maps, as they did until 2026-11-26: `AXCENITY_NO_CUT_OUT_SHADOWS`
/// asks for it, to measure what casting through their holes costs
/// (`docs/rendering/shadows.md`).
fn cut_outs_cast_whole() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_NO_CUT_OUT_SHADOWS").is_some())
}

/// How many of the sun's nearest cascades a cut-out other than a hair card
/// casts through its holes in, as a renderer starts: all of them, or
/// `AXCENITY_CUT_OUT_CASCADES` (0 to 4), to measure what the far ones cost
/// and show (`docs/rendering/shadows.md`). Past them it casts its whole mesh.
pub(super) fn cut_out_cascades() -> usize {
    std::env::var("AXCENITY_CUT_OUT_CASCADES")
        .ok()
        .and_then(|asked| asked.trim().parse::<usize>().ok())
        .map_or(SHADOW_CASCADES, |asked| asked.min(SHADOW_CASCADES))
}

/// What `item` is, for the order solid items are drawn in and the GPU's
/// time by what is drawn.
fn drawn_part(item: &DrawItem) -> DrawnPart {
    if item.material.terrain.is_some() {
        DrawnPart::Terrain
    } else if item.cull_distance > 0.0 {
        DrawnPart::Scattered
    } else {
        DrawnPart::Items
    }
}

/// Which distance band a point `from` the camera is in, the nearer the
/// smaller: bands widen by half with distance, so a forest's many layers of
/// trees are drawn near to far in a handful of batches of each mesh.
fn distance_band(point: Vec3, camera: Vec3) -> u8 {
    let distance = point.distance(camera);
    if distance.is_nan() {
        return u8::MAX;
    }
    (((distance / NEAREST_BAND).max(1.0).log2() * BANDS_PER_DOUBLING) as u8).min(u8::MAX - 1)
}

/// How far the nearest distance band reaches, in units.
const NEAREST_BAND: f32 = 12.0;
/// How many distance bands each doubling of the distance is cut into.
const BANDS_PER_DOUBLING: f32 = 1.7;

/// The key of the surface shader `item` is drawn with, or `None` for the
/// standard material's. Terrain has its own shader.
fn shader_key(item: &DrawItem) -> Option<u64> {
    let material = &item.material;
    if material.terrain.is_some() || material.water.is_some() {
        return None;
    }
    material.surface_shader.as_ref().map(|shader| shader.key())
}

/// The textures an item is drawn with, in binding order (see
/// [`MATERIAL_TEXTURES`]). Terrain draws its own layers instead.
pub(super) fn material_textures(
    item: &DrawItem,
) -> [Option<&Arc<dyn TextureSource>>; MATERIAL_TEXTURES] {
    if item.material.terrain.is_some() {
        return [None; MATERIAL_TEXTURES];
    }
    let material = &item.material;
    let maps = &material.maps;
    // Skin's makeup and marking masks (ADR-0042) take the metalness,
    // emissive and opacity maps' places: skin with layers reads none of
    // them.
    if let Some(layers) = skin_layers(material) {
        let [first, second, third] = &layers.masks;
        return [
            material.base_color_texture.as_ref(),
            maps.normal.as_ref().map(|map| &map.texture),
            Some(first),
            maps.roughness.as_ref().map(|map| &map.texture),
            skin_second_colour(material)
                .map(|(map, _)| map)
                .or(maps.occlusion.as_ref().map(|map| &map.texture)),
            Some(second),
            Some(third),
            match &material.shading {
                Shading::Skin(skin) => skin_specular_place(skin),
                _ => None,
            },
        ];
    }
    // A hair card's atlas data takes the metalness map's place (hair isn't
    // metal) and its flow map the specular map's (hair.wgsl).
    if let Shading::Hair(hair) = &material.shading
        && material.water.is_none()
    {
        return [
            material.base_color_texture.as_ref(),
            maps.normal.as_ref().map(|map| &map.texture),
            hair.data.as_ref(),
            maps.roughness.as_ref().map(|map| &map.texture),
            maps.occlusion.as_ref().map(|map| &map.texture),
            maps.emissive.as_ref(),
            maps.opacity.as_ref().map(|map| &map.texture),
            hair.flow.as_ref(),
        ];
    }
    // Water's ground map takes the roughness map's place (water reads
    // none), in its vertex stage too (`water_ground_depth`).
    let ground = material
        .water
        .and(material.water_ground.as_ref())
        .map(|ground| &ground.texture);
    [
        material.base_color_texture.as_ref(),
        maps.normal.as_ref().map(|map| &map.texture),
        maps.metalness.as_ref().map(|map| &map.texture),
        ground.or(maps.roughness.as_ref().map(|map| &map.texture)),
        // A skin's second colour map takes the occlusion map's place.
        skin_second_colour(material)
            .map(|(map, _)| map)
            .or(maps.occlusion.as_ref().map(|map| &map.texture)),
        maps.emissive.as_ref(),
        // A height map takes the opacity map's place when there's none.
        parallax_height(material)
            .or(maps.opacity.as_ref())
            .map(|map| &map.texture),
        // A toon ramp takes the specular map's place, and so does skin's
        // defined normal map (skin reads no specular map), and a detail
        // map when there's no specular map.
        match &material.shading {
            Shading::Toon(toon) if material.water.is_none() => toon.ramp.as_ref(),
            Shading::Skin(skin) if material.water.is_none() => skin_specular_place(skin),
            _ => detail_map(material)
                .map(|detail| &detail.texture)
                .or(maps.specular.as_ref()),
        },
    ]
}

/// The slope a skin's wrinkle map stands for (`MapsUniform::specular`'s
/// x), or 0 without one or with a defined normal map in its place.
fn skin_wrinkle_slope(material: &crate::Material) -> f32 {
    match &material.shading {
        Shading::Skin(skin) if skin.defined_normal.is_none() && material.water.is_none() => skin
            .wrinkles
            .as_ref()
            .map_or(0.0, |wrinkles| wrinkles.slope.max(0.0)),
        _ => 0.0,
    }
}

/// What a skin draws in the specular map's place: its defined normal map,
/// or else its wrinkle map (skin reads no specular map).
fn skin_specular_place(skin: &crate::SkinShading) -> Option<&Arc<dyn TextureSource>> {
    skin.defined_normal
        .as_ref()
        .or(skin.wrinkles.as_ref().map(|wrinkles| &wrinkles.map))
}

/// The detail map `material` is drawn with, in the specular map's place:
/// standard shading with no specular map, water or terrain, tiled and
/// strong enough to show.
fn detail_map(material: &Material) -> Option<&crate::DetailMap> {
    let drawn = matches!(material.shading, Shading::Standard)
        && material.water.is_none()
        && material.terrain.is_none()
        && material.maps.specular.is_none();
    material
        .maps
        .detail
        .as_ref()
        .filter(|detail| drawn && detail.tiling > 0.0 && detail.strength > 0.0)
}

/// The height map `material` is drawn with depth by, in the opacity map's
/// place: standard shading with no opacity map, water or terrain, and a
/// depth above 0.
fn parallax_height(material: &Material) -> Option<&ChannelMap> {
    let maps = &material.maps;
    let drawn = matches!(material.shading, Shading::Standard)
        && material.water.is_none()
        && material.terrain.is_none()
        && material.surface_shader.is_none()
        && maps.opacity.is_none()
        && maps.parallax_depth > 0.0;
    maps.height.as_ref().filter(|_| drawn)
}

/// A skin's second colour map and how much of it shows (ADR-0048: a skin
/// between two photographed ages), when it is drawn: it rides in the
/// occlusion map's place, so not on a skin with an occlusion map, and not
/// at none of it.
fn skin_second_colour(material: &Material) -> Option<(&Arc<dyn TextureSource>, f32)> {
    match &material.shading {
        Shading::Skin(skin)
            if material.water.is_none()
                && material.terrain.is_none()
                && material.maps.occlusion.is_none() =>
        {
            skin.second_colour
                .as_ref()
                .map(|(map, amount)| (map, amount.clamp(0.0, 1.0)))
                .filter(|(_, amount)| *amount > 0.0)
        }
        _ => None,
    }
}

/// A skin material's makeup and markings, when it has them (water and
/// terrain never do).
fn skin_layers(material: &Material) -> Option<&SkinLayers> {
    match &material.shading {
        Shading::Skin(skin) if material.water.is_none() && material.terrain.is_none() => {
            skin.layers.as_deref()
        }
        _ => None,
    }
}

/// Where a skin's makeup and markings ride in its uniform (skin.wgsl's
/// `skin_layered`): the surface shader's values (skin has none), the toon
/// values and the specular map's last two (skin reads neither). Returns
/// (`params`, `toon`, the specular row's z and w).
///
/// - `params[0..6]`: each makeup layer's colour in linear light (red
///   below 0: the skin's own tone) and its opacity;
/// - `params[6]`, `params[7].xy`: each layer's roughness (below 0: the
///   skin's own);
/// - `params[7].zw`: the freckles' amount and opacity;
/// - `toon`: the moles' amount and opacity, the scar's opacity, the
///   freckles' seed;
/// - specular z 1 (the masks are bound), w the moles' seed.
fn skin_layer_uniform(layers: &SkinLayers) -> ([[f32; 4]; SURFACE_PARAMETERS], [f32; 4], [f32; 2]) {
    let mut params = [[0.0; 4]; SURFACE_PARAMETERS];
    let mut roughness = [-1.0; SKIN_MAKEUP_LAYERS];
    for (index, layer) in layers.makeup.iter().enumerate() {
        let opacity = layer.opacity.clamp(0.0, 1.0);
        let colour = match layer.colour {
            Some(colour) => linear_color(colour.map(|c| c.clamp(0.0, 1.0))),
            None => Vec3::new(-1.0, 0.0, 0.0),
        };
        params[index] = colour.extend(opacity).to_array();
        roughness[index] = layer.roughness.map_or(-1.0, |r| r.clamp(0.0, 1.0));
    }
    let share = |value: f32| value.clamp(0.0, 1.0);
    let seed = |value: f32| value.rem_euclid(1.0);
    params[6] = [roughness[0], roughness[1], roughness[2], roughness[3]];
    params[7] = [
        roughness[4],
        roughness[5],
        share(layers.freckles.amount),
        share(layers.freckles.opacity),
    ];
    let toon = [
        share(layers.moles.amount),
        share(layers.moles.opacity),
        share(layers.scar),
        seed(layers.freckles.seed),
    ];
    (params, toon, [1.0, seed(layers.moles.seed)])
}

/// Where a hair material's colour values ride in its uniform (hair.wgsl's
/// `hair_colour`), in the surface shader's place:
///
/// - `params[0]`: melanin, redness, tip lightening, the dye's amount;
/// - `params[1]`: the dye's colour (linear), the root's melanin;
/// - `params[2]`: the root's length, the streaks' amount and melanin;
/// - `params[3]`: the tint (linear), applied last.
fn hair_uniform(hair: &HairShading) -> [[f32; 4]; SURFACE_PARAMETERS] {
    let mut params = [[0.0; 4]; SURFACE_PARAMETERS];
    let share = |value: f32| value.clamp(0.0, 1.0);
    let offset = |value: f32| value.clamp(-1.0, 1.0);
    params[0] = [
        offset(hair.melanin),
        offset(hair.redness),
        share(hair.tip_lightening),
        share(hair.dye_amount),
    ];
    params[1] = linear_color(hair.dye.map(share))
        .extend(offset(hair.root_melanin))
        .to_array();
    params[2] = [
        share(hair.root_length),
        share(hair.streaks),
        offset(hair.streak_melanin),
        0.0,
    ];
    params[3] = linear_color(hair.tint.map(|c| c.max(0.0)))
        .extend(0.0)
        .to_array();
    params
}

/// A standard material's clear coat, in the toon values' place, which the
/// standard shading reads nothing else from but the height map's depth
/// (`y`): its strength in `x`, its roughness in `w` (lighting.wgsl's
/// `clear_coat`). None on a leaf, which is lit apart (`lit_leaf`).
fn clear_coat_uniform(material: &Material) -> [f32; 4] {
    let coat = material.clear_coat.clamp(0.0, 1.0);
    if coat <= 0.0 || material.translucency > 0.0 || material.terrain.is_some() {
        return [0.0; 4];
    }
    [
        coat,
        0.0,
        0.0,
        material.clear_coat_roughness.clamp(0.0, 1.0),
    ]
}

/// How retroreflective `material` is, for [`MapsUniform::levels`]'s `z`
/// (lighting.wgsl's `retroreflection`): 0 to 1 on what the standard
/// shading lights as a solid surface, 0 on anything else (a leaf, water,
/// terrain, toon, skin, hair, cloth or a surface shader).
fn retroreflection_uniform(material: &Material, shading: f32) -> f32 {
    let retro = material.retroreflection;
    if !retro.is_finite()
        || retro <= 0.0
        || shading != SHADING_STANDARD
        || material.water.is_some()
        || material.terrain.is_some()
        || material.translucency > 0.0
        || material.surface_shader.is_some()
    {
        return 0.0;
    }
    retro.min(1.0)
}

/// [`MapsUniform::aging`] and [`MapsUniform::aging_place`] for
/// `material`'s Weathering (aging.wgsl's `aged`): all 0 for none, and on
/// what isn't lit by the standard shading as a solid surface (a leaf,
/// water, terrain, toon, skin, hair or cloth).
fn aging_uniform(material: &Material) -> ([f32; 4], [f32; 4]) {
    let Some(aging) = material.aging.filter(|aging| !aging.is_none()) else {
        return ([0.0; 4], [0.0; 4]);
    };
    if material.water.is_some()
        || material.terrain.is_some()
        || material.translucency > 0.0
        || !matches!(material.shading, Shading::Standard)
    {
        return ([0.0; 4], [0.0; 4]);
    }
    aging_values(&aging)
}

/// [`MapsUniform::aging`] and [`MapsUniform::aging_place`] for `aging`, as
/// aging.wgsl's `aged_by` takes them (also a painted part's layers', in
/// renderer/terrain.rs).
pub(super) fn aging_values(aging: &crate::Aging) -> ([f32; 4], [f32; 4]) {
    let share = |value: f32| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let ground = aging.ground.filter(|y| y.is_finite()).unwrap_or(-1.0e9);
    let under = if aging.steel_under {
        2.0
    } else {
        f32::from(aging.wood_under)
    };
    // Seeds 0, 1, 2… spread over 0 to 1 (the golden ratio's steps).
    let seed = if aging.seed.is_finite() {
        (aging.seed * 0.618_034).rem_euclid(1.0)
    } else {
        0.0
    };
    (
        [
            share(aging.moss),
            share(aging.damp),
            share(aging.rust),
            share(aging.peel),
        ],
        [
            // Never exactly 0, so the fast path above sees the aging.
            share(aging.grime).max(1.0e-6),
            ground,
            aging.damp_height.clamp(0.0, 50.0),
            // What's under the paint, in its whole part: 0 plaster, 1 wood,
            // 2 painted steel.
            under + seed.min(0.999),
        ],
    )
}

/// The way `aging`'s wood grain runs and how long its piece is, as
/// aging.wgsl's `grain_of` reads them from [`MapsUniform::levels`]' `w`: 0
/// for none (or no wood under its paint), else 1 plus its tilt from level
/// in whole degrees (0 to 90) times 400, plus its heading round the up
/// axis (0 to 359), plus half the piece's length along it ([`crate::Aging`]
/// `grain`'s length) in tenths of a unit (at most 45 units) times 36400:
/// whole numbers a float holds exactly, and a degree is plenty for a
/// crack's way.
pub(super) fn grain_code(aging: &crate::Aging) -> f32 {
    let Some([x, y, z]) = aging.grain.filter(|_| aging.wood_under) else {
        return 0.0;
    };
    let length = (x * x + y * y + z * z).sqrt();
    if !length.is_finite() || length <= 1.0e-6 {
        return 0.0;
    }
    // Either way along it: point it up (or, level, to +x's side).
    let (x, y, z) = if y < 0.0 { (-x, -y, -z) } else { (x, y, z) };
    let tilt = (y / length).clamp(0.0, 1.0).asin().to_degrees().round();
    // (Straight up has no heading.)
    let heading = if tilt >= 90.0 {
        0.0
    } else {
        z.atan2(x).to_degrees().round().rem_euclid(360.0)
    };
    let tenths = (length * 10.0).round().min(450.0);
    1.0 + tilt * 400.0 + heading + tenths * 36400.0
}

/// [`MapsUniform::shading`] and [`MapsUniform::toon`] for `material`.
/// Water draws its own way, as standard.
fn shading_uniform(material: &Material) -> ([f32; 4], [f32; 4]) {
    if material.water.is_some() {
        return ([SHADING_STANDARD, 0.0, 0.0, 0.0], [0.0; 4]);
    }
    match &material.shading {
        Shading::Standard => (
            [
                SHADING_STANDARD,
                material.translucency.clamp(0.0, 1.0),
                // shader.wgsl's `glossy_leaf`.
                if material.glossy_leaf { 1.0 } else { 0.0 },
                // Its `keeps_leaves`: the Season leaves it be (1), or its
                // species' turn (`season_shift`, 0.4 a whole shift); 2 for
                // thin cloth (shader.wgsl's `lit_thin_cloth`), which the
                // Season leaves be too; 3 for thin glass.
                if material.thin_cloth && material.translucency > 0.0 {
                    if material.thin_glass { 3.0 } else { 2.0 }
                } else if material.evergreen {
                    1.0
                } else if material.season_shift.is_finite() {
                    material.season_shift.clamp(-1.0, 1.0) * 0.4
                } else {
                    0.0
                },
            ],
            clear_coat_uniform(material),
        ),
        Shading::Unlit => ([SHADING_UNLIT, 0.0, 0.0, 0.0], [0.0; 4]),
        // hair.wgsl: which maps are bound (1 the atlas data, 2 the flow)
        // and 4 for a shell (single-sided, or marked one: `hair_shell`), the cuticle tilt's
        // scale and the secondary's strength; the colour values ride in
        // `params` (`hair_uniform`).
        Shading::Hair(hair) => (
            [
                SHADING_HAIR,
                f32::from(
                    u8::from(hair.data.is_some())
                        + 2 * u8::from(hair.flow.is_some())
                        + 4 * u8::from(!material.double_sided || hair.shell),
                ),
                hair.shift.clamp(0.0, 2.0),
                hair.secondary.clamp(0.0, 2.0),
            ],
            [0.0; 4],
        ),
        // cloth.wgsl: the sheen's roughness, the anisotropy and its turn;
        // the sheen's colour (linear) in the toon row.
        Shading::Cloth(cloth) => (
            [
                SHADING_CLOTH,
                cloth.sheen_roughness.clamp(0.0, 1.0),
                cloth.anisotropy.clamp(-1.0, 1.0),
                cloth.anisotropy_rotation,
            ],
            linear_color(cloth.sheen_colour.map(|c| c.max(0.0)))
                .extend(0.0)
                .to_array(),
        ),
        // skin.wgsl: the defined normal map's share (none without one),
        // how far light spreads, and whether that map is BC5.
        Shading::Skin(skin) => {
            let defined = skin.defined_normal.as_ref();
            (
                [
                    SHADING_SKIN,
                    defined.map_or(0.0, |_| skin.normal_blend.clamp(0.0, 1.0)),
                    skin.scatter.clamp(0.0, 4.0),
                    f32::from(defined.is_some_and(|map| !map.bc5_levels().is_empty())),
                ],
                [0.0; 4],
            )
        }
        Shading::Toon(toon) => {
            let steps = if toon.ramp.is_some() {
                0.0
            } else {
                toon.steps.max(1) as f32
            };
            (
                [
                    SHADING_TOON,
                    steps,
                    toon.softness.clamp(0.0, 1.0),
                    toon.highlight.clamp(0.0, 1.0),
                ],
                [toon.rim.max(0.0), 0.0, 0.0, 0.0],
            )
        }
    }
}

/// [`MapsUniform::outline`] for `material`: none for water and terrain.
fn outline_uniform(material: &Material) -> [f32; 4] {
    match material.outline {
        Some(outline)
            if outline.width > 0.0 && material.water.is_none() && material.terrain.is_none() =>
        {
            linear_color(outline.color).extend(outline.width).to_array()
        }
        _ => [0.0; 4],
    }
}

/// The material binding an item is drawn with (see [`MaterialKey`]).
#[cfg(test)]
pub(super) fn material_key(item: &DrawItem) -> MaterialKey {
    material_key_with(item, &mut LastArrays::default())
}

/// [`material_key`] for one item after another: a terrain chunk's key
/// reuses what `last` kept of the chunk before it (`terrain::LastArrays`).
pub(super) fn material_key_with(item: &DrawItem, last: &mut LastArrays) -> MaterialKey {
    if let Some(surface) = &item.material.terrain {
        return MaterialKey {
            terrain: super::terrain::terrain_key_with(surface, last),
            ..MaterialKey::default()
        };
    }
    let textures = material_textures(item).map(|source| source.map(|source| source.key()));
    // Water's values ride in the surface shader's place: water has none.
    let mut params = item.material.surface_parameters;
    if let Some(water) = &item.material.water {
        params = [[0.0; 4]; SURFACE_PARAMETERS];
        params[..4].copy_from_slice(&super::water::water_params(water));
        params[6] = super::water::swell_params(water);
        params[7] = super::water::turbidity_params(water);
        if let Some(ground) = &item.material.water_ground {
            params[4..6].copy_from_slice(&super::water::ground_params(ground));
        }
    }
    let (shading, mut toon) = shading_uniform(&item.material);
    let outline = outline_uniform(&item.material);
    // Hair's colour values ride in the surface shader's place.
    if let Shading::Hair(hair) = &item.material.shading
        && item.material.water.is_none()
        && item.material.terrain.is_none()
    {
        params = hair_uniform(hair);
    }
    // Skin's makeup and markings ride where skin reads nothing else.
    let layered = skin_layers(&item.material).map(skin_layer_uniform);
    let mut skin_specular = [0.0; 2];
    if let Some((layer_params, layer_toon, specular)) = layered {
        params = layer_params;
        toon = layer_toon;
        skin_specular = specular;
    }
    let (aging, aging_place) = aging_uniform(&item.material);
    let retro = retroreflection_uniform(&item.material, shading[0]);
    if textures.iter().all(Option::is_none)
        && params == [[0.0; 4]; SURFACE_PARAMETERS]
        && shading == [SHADING_STANDARD, 0.0, 0.0, 0.0]
        && toon == [0.0; 4]
        && outline[3] == 0.0
        && aging == [0.0; 4]
        && aging_place[0] == 0.0
        && item.material.wire_radius <= 0.0
        && retro == 0.0
        && item.material.mouth_shade.is_none()
    {
        return MaterialKey::default();
    }
    // A height map's depth rides in the toon values' place, which the
    // standard shading reads nothing else from (shader.wgsl's
    // `with_parallax`).
    let height = parallax_height(&item.material);
    if height.is_some() {
        toon[1] = item.material.maps.parallax_depth;
    }
    // How its maps hide their repeats (shader.wgsl's `varied`): patches in
    // the toon values' place too, the shuffle after the UV offset.
    // Not under a cut-out's: the depth prepass and shadows test its cut
    // where its maps are, unshuffled.
    let standard = shading[0] == SHADING_STANDARD
        && item.material.water.is_none()
        && item.material.surface_shader.is_none();
    let mut variety = if standard {
        item.material.variety
    } else {
        crate::Variety::default()
    };
    if item.material.alpha_cutoff > 0.0 {
        variety.shuffle = 0.0;
    }
    toon[2] = if standard {
        variety.patches.clamp(0.0, 1.0)
    } else {
        toon[2]
    };
    let detail = detail_map(&item.material).map_or(skin_specular, |detail| {
        [detail.tiling, detail.strength.min(2.0)]
    });
    let maps = &item.material.maps;
    let mask = |map: &Option<ChannelMap>| {
        let mut mask = [0.0; 4];
        mask[map.as_ref().map_or(0, |map| map.channel as usize)] = 1.0;
        mask
    };
    let inverted = |map: &Option<ChannelMap>| f32::from(map.as_ref().is_some_and(|map| map.invert));
    let used = |used: bool| f32::from(used);
    let uniform = MapsUniform {
        metalness: mask(&maps.metalness),
        roughness: mask(&maps.roughness),
        occlusion: mask(&maps.occlusion),
        opacity: mask(&height.cloned().or_else(|| maps.opacity.clone())),
        invert: [
            inverted(&maps.metalness),
            inverted(&maps.roughness),
            inverted(&maps.occlusion),
            inverted(&height.cloned().or_else(|| maps.opacity.clone())),
        ],
        settings: [
            maps.normal.as_ref().map_or(0.0, |map| map.scale),
            if maps.normal.as_ref().is_some_and(|map| map.flip_green) {
                -1.0
            } else {
                1.0
            },
            if maps.occlusion.is_some() {
                maps.occlusion_strength.clamp(0.0, 1.0)
            } else {
                0.0
            },
            // (Skin's layers take the opacity map's place.)
            used(maps.opacity.is_some() && layered.is_none()),
        ],
        specular: [
            // A standard material's specular map, or the slope a skin's
            // wrinkle map's red and green 0 and 1 stand for (skin.wgsl's
            // `skin_wrinkled`; 0: none).
            if shading[0] == SHADING_SKIN {
                skin_wrinkle_slope(&item.material)
            } else {
                used(maps.specular.is_some() && shading[0] == SHADING_STANDARD)
            },
            // A BC5 normal map has no blue: the shader works it out.
            used(
                maps.normal
                    .as_ref()
                    .is_some_and(|map| !map.texture.bc5_levels().is_empty()),
            ),
            // Skin's specular values, or a standard material's detail
            // map's tiling and strength (shader.wgsl's `with_detail`).
            detail[0],
            detail[1],
        ],
        uv_matrix: uv_matrix(&item.material),
        uv_offset: [
            item.material.uv_offset[0],
            item.material.uv_offset[1],
            // How much of a skin's second colour map shows (skin.wgsl's
            // place for it: the occlusion map's).
            skin_second_colour(&item.material).map_or(0.0, |(_, amount)| amount),
            variety.shuffle.clamp(0.0, 1.0),
        ],
        shading,
        toon,
        outline,
        params,
        aging,
        aging_place,
        // (`levels[0]` is set by `create_material`.) A wire's radius
        // (shader.wgsl's `wire_spread`), standard shading only, then how
        // retroreflective it is (lighting.wgsl's `retroreflection`).
        levels: [
            0.0,
            wire_radius(&item.material, standard),
            retro,
            if aging_place[0] > 0.0 {
                item.material.aging.map_or(0.0, |aging| grain_code(&aging))
            } else {
                0.0
            },
        ],
        // (Set by the scene's material loop: `cut_out_levels.rs`.)
        coverage: [[1.0; 4]; 3],
        mouth: mouth_uniform(&item.material, standard),
    };
    MaterialKey {
        textures,
        maps: bytemuck::cast(uniform),
        terrain: Default::default(),
    }
}

/// A mouth's shade as the shader takes it ([`crate::MouthShade`]): its
/// front, where it starts to darken behind it, over how far, and its
/// darkest share, standard shading only; all 0 (none) for anything else,
/// or one that doesn't darken over any distance.
fn mouth_uniform(material: &Material, standard: bool) -> [f32; 4] {
    match material.mouth_shade {
        Some(shade)
            if standard
                && shade.to > shade.from
                && [shade.front, shade.from, shade.to]
                    .iter()
                    .all(|v| v.is_finite()) =>
        {
            [
                shade.front,
                shade.from,
                shade.to - shade.from,
                shade.darkest.clamp(0.0, 1.0),
            ]
        }
        _ => [0.0; 4],
    }
}

/// A wire's radius as the shader takes it ([`Material::wire_radius`]): 0
/// for anything else, and for a wire that isn't drawn with standard
/// shading.
fn wire_radius(material: &Material, standard: bool) -> f32 {
    if standard && is_wire(material) {
        material.wire_radius
    } else {
        0.0
    }
}

/// Whether `material` is a wire's ([`Material::wire_radius`]) drawn as
/// one: solid, with the standard shading, no holes and no shader of its
/// own.
pub(super) fn is_wire(material: &Material) -> bool {
    material.wire_radius.is_finite()
        && material.wire_radius > 0.0
        && material.opacity >= 1.0
        && material.alpha_cutoff <= 0.0
        && matches!(material.shading, Shading::Standard)
        && material.surface_shader.is_none()
        && material.water.is_none()
        && material.terrain.is_none()
}

/// How strong the sun's light bounced in under plants' crowns is
/// (lighting.wgsl's `canopy_bounce`): [`CANOPY_BOUNCE`], or
/// `AXCENITY_CANOPY_BOUNCE=<strength>` to tune it, and 0 (as before it
/// was added) with `AXCENITY_NO_CANOPY_BOUNCE=1`, to compare in one build.
pub(super) fn canopy_bounce_strength() -> f32 {
    static STRENGTH: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STRENGTH.get_or_init(|| {
        if std::env::var_os("AXCENITY_NO_CANOPY_BOUNCE").is_some() {
            return 0.0;
        }
        std::env::var("AXCENITY_CANOPY_BOUNCE")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(CANOPY_BOUNCE)
    })
}

/// [`canopy_bounce_strength`] unless set: as much of the bounce as a
/// forest floor's shade takes (tuned on the Taiga sample's pines at High,
/// ray traced GI off, for a gentle lift).
const CANOPY_BOUNCE: f32 = 1.0;

/// The [`MapsUniform`] a key was made from. The default key's is the plain
/// material's: no maps.
pub(super) fn maps_uniform_of(key: &MaterialKey) -> MapsUniform {
    if *key == MaterialKey::default() {
        let red = [1.0, 0.0, 0.0, 0.0];
        return MapsUniform {
            metalness: red,
            roughness: red,
            occlusion: red,
            opacity: red,
            invert: [0.0; 4],
            settings: [0.0, 1.0, 0.0, 0.0],
            specular: [0.0; 4],
            uv_matrix: [1.0, 0.0, 0.0, 1.0],
            uv_offset: [0.0; 4],
            shading: [SHADING_STANDARD, 0.0, 0.0, 0.0],
            toon: [0.0; 4],
            outline: [0.0; 4],
            params: [[0.0; 4]; SURFACE_PARAMETERS],
            aging: [0.0; 4],
            aging_place: [0.0; 4],
            levels: [0.0; 4],
            coverage: [[1.0; 4]; 3],
            mouth: [0.0; 4],
        };
    }
    bytemuck::cast(key.maps)
}

/// The columns of the 2×2 matrix that scales, then turns, a material's
/// texture coordinates. Turning by `r` takes (u, v) to
/// (u cos r + v sin r, v cos r - u sin r): counter-clockwise in the
/// texture, whose V runs down (glTF's `KHR_texture_transform`).
pub(super) fn uv_matrix(material: &Material) -> [f32; 4] {
    let [su, sv] = material.uv_scale;
    let (sin, cos) = material.uv_rotation.sin_cos();
    [cos * su, -sin * su, sin * sv, cos * sv]
}

/// The GPU data for one item, or `None` if it can't be seen.
#[cfg(test)]
pub(super) fn instance_raw(item: &DrawItem) -> Option<InstanceRaw> {
    instance_raw_with(item, &mut LinearColors::default())
}

/// The last base and glow colors turned to linear light, kept because
/// items drawn one after another mostly share them (a batch's) and the
/// conversion takes a power per channel.
#[derive(Default)]
pub(super) struct LinearColors {
    base: Option<([f32; 3], Vec3)>,
    emissive: Option<([f32; 3], Vec3)>,
}

impl LinearColors {
    fn convert(slot: &mut Option<([f32; 3], Vec3)>, color: [f32; 3]) -> Vec3 {
        match slot {
            Some((last, linear)) if *last == color => *linear,
            _ => {
                let linear = linear_color(color);
                *slot = Some((color, linear));
                linear
            }
        }
    }
}

/// [`instance_raw`], converting colors through `colors`.
pub(super) fn instance_raw_with(item: &DrawItem, colors: &mut LinearColors) -> Option<InstanceRaw> {
    // A shape squashed flat has no inverse, and can't be seen anyway.
    if is_flat(item) {
        return None;
    }
    let model3 = Mat3::from_mat4(item.transform);
    let material = &item.material;
    let base_color = LinearColors::convert(&mut colors.base, material.base_color);
    let emissive = LinearColors::convert(&mut colors.emissive, material.emissive);
    Some(InstanceRaw {
        model: item.transform.to_cols_array_2d(),
        normal_matrix: model3.inverse().transpose().to_cols_array_2d(),
        base_color_opacity: base_color.extend(material.opacity).to_array(),
        emissive_fade: emissive.extend(1.0).to_array(),
        surface: [
            material.metalness,
            material.roughness,
            material.alpha_cutoff,
            item.uv_tile,
        ],
        skin: [0, 0],
        sway: instance_sway(item),
    })
}

/// [`InstanceRaw::sway`] of `item`: how it sways, its decal role and its
/// [`WeatherSurface`] (the whole part of w is the role plus four times the
/// weather code: `item_role` and `item_weather` in shader.wgsl).
pub(super) fn instance_sway(item: &DrawItem) -> [f32; 4] {
    let mut sway = match item.sway {
        Some(sway) if !sway.is_still() => {
            // The flutter rides in the fraction of the decal role.
            [
                sway.base,
                1.0 / sway.height,
                sway.strength,
                sway.flutter.clamp(0.0, 0.95),
            ]
        }
        _ => [0.0; 4],
    };
    // `ROLE_CHARACTER` and `ROLE_DECAL` in shader.wgsl.
    sway[3] += match item.decal_role {
        DecalRole::Surface => 0.0,
        DecalRole::Character => 1.0,
        DecalRole::Decal => 2.0,
    };
    // `WEATHER_INTERIOR` and `WEATHER_EXTERIOR` in lighting.wgsl.
    sway[3] += 4.0
        * match item.weather {
            WeatherSurface::Auto => 0.0,
            WeatherSurface::Interior => 1.0,
            WeatherSurface::Exterior | WeatherSurface::SnowBank => 2.0,
        };
    sway
}

/// Whether `item` is squashed flat (size 0 on some axis): such a shape
/// has no instance ([`instance_raw_with`]) and can't be seen.
pub(super) fn is_flat(item: &DrawItem) -> bool {
    Mat3::from_mat4(item.transform).determinant().abs() < 1e-12
}

/// Converts an sRGB color (as people pick it) to linear light (what shading
/// math needs).
pub(super) fn linear_color([r, g, b]: [f32; 3]) -> Vec3 {
    fn channel(c: f32) -> f32 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    Vec3::new(channel(r), channel(g), channel(b))
}

/// How much of the sun's light that comes through a leaf goes on forward,
/// as it was going, rather than evenly every way (realism pass RP8). A
/// leaf lit from behind glows brightest looking toward the sun through it,
/// as Unreal's two-sided foliage and real leaves do; before RP8 it was
/// spread evenly, so a crown looked the same from every side.
pub(super) const LEAF_FORWARD_SHARE: f32 = 0.7;
/// How far forward that share goes: Henyey-Greenstein's g, from 0 (every
/// way alike) toward 1 (straight on).
pub(super) const LEAF_FORWARD_G: f32 = 0.5;
/// How far round onto a leaf's sunny side the sun's light still comes
/// through (in the cosine of the angle, as a wrap): light bends through a
/// crown's leaves, so a card turned a little toward the sun isn't dark
/// behind. 0 before RP8.
pub(super) const LEAF_WRAP: f32 = 0.35;

/// `Frame::leaves`: [`LEAF_FORWARD_SHARE`], [`LEAF_FORWARD_G`],
/// [`LEAF_WRAP`] and the forward lobe's scale. `AXCENITY_NO_LEAF_LIGHT`
/// set: as before RP8 (all evenly, no wrap), to compare with it;
/// `AXCENITY_LEAF_LIGHT=share,g,wrap` tries other values.
pub(super) fn leaf_light() -> [f32; 4] {
    static LIGHT: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
    *LIGHT.get_or_init(|| {
        let [share, g, wrap] = if std::env::var_os("AXCENITY_NO_LEAF_LIGHT").is_some() {
            [0.0; 3]
        } else {
            std::env::var("AXCENITY_LEAF_LIGHT")
                .ok()
                .and_then(|text| parse_leaf_light(&text))
                .unwrap_or([LEAF_FORWARD_SHARE, LEAF_FORWARD_G, LEAF_WRAP])
        };
        [share, g, wrap, forward_lobe_scale(g)]
    })
}

/// `share,g,wrap`, each clamped to what the shader can take.
fn parse_leaf_light(text: &str) -> Option<[f32; 3]> {
    let values: Vec<f32> = text
        .split(',')
        .map(|value| value.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [share, g, wrap] = values[..] else {
        return None;
    };
    Some([
        share.clamp(0.0, 1.0),
        g.clamp(0.0, 0.95),
        wrap.clamp(0.0, 1.0),
    ])
}

/// What Henyey-Greenstein's phase function with `g` is scaled by so that
/// light coming straight through passes as much as an even spread (`1/π`
/// a steradian): one over its cosine-weighted integral over the far side.
/// At `g` 0 that's 4, and `4 · 1/4π` is the even spread's `1/π`.
pub(super) fn forward_lobe_scale(g: f32) -> f32 {
    const STEPS: u32 = 256;
    let phase = |mu: f32| {
        (1.0 - g * g) / (4.0 * std::f32::consts::PI * (1.0 + g * g - 2.0 * g * mu).powf(1.5))
    };
    // 2π ∫₀¹ p(μ) μ dμ, by the midpoint rule.
    let integral: f32 = (0..STEPS)
        .map(|i| {
            let mu = (i as f32 + 0.5) / STEPS as f32;
            phase(mu) * mu
        })
        .sum::<f32>()
        * 2.0
        * std::f32::consts::PI
        / STEPS as f32;
    1.0 / integral
}

#[cfg(test)]
mod light_spans_tests {
    use super::*;

    fn lamp(position: Vec3, range: f32) -> Light {
        Light {
            position,
            color: [1.0; 3],
            brightness: 1.0,
            range,
            cone: None,
            rect: None,
            point_shadows: None,
            highlights: Default::default(),
            radius: 0.0,
            room: None,
        }
    }

    /// However far a light stands and however far it reaches, its slices
    /// are worked out without a panic, and each slice it reaches lists it
    /// on the tile under the middle of its sphere when that's in view.
    #[test]
    fn a_lights_spans_are_found_at_every_distance_and_reach() {
        let size = (1920, 1080);
        let tile_size = 64;
        let camera = Vec3::new(-4.0, 4.6, -56.0);
        let mut list = super::super::tests::list_of(Vec::new());
        list.camera = Camera {
            position: camera,
            look_at: Vec3::new(-6.0, 3.5, -22.0),
            fov_y_degrees: 70.0,
        };
        let view_proj = view_projection(&list, 16.0 / 9.0);
        let forward = (Vec3::new(-6.0, 3.5, -22.0) - camera).normalize();
        let mut checked = 0;
        for step in 0..4000 {
            let distance = 0.5 + step as f32 * 0.0731;
            for range in [0.3, 1.0, 4.0, 12.5, 30.0, 48.0, 47.9917, 120.0] {
                let light = lamp(camera + forward * distance, range);
                let Some(whole) = light_tiles(view_proj, &light, size, tile_size) else {
                    continue;
                };
                let spans = light_spans(view_proj, &light, camera, whole, size, tile_size);
                // The slice of the sphere's middle, if it's past the camera,
                // lists it.
                if distance > range {
                    let slice = light_slice(distance);
                    assert!(
                        spans.iter().any(|&(listed, _)| listed == slice),
                        "a light {distance} away reaching {range} is in its middle's slice"
                    );
                }
                checked += 1;
            }
        }
        assert!(checked > 10_000);
        // The streetlight that closed the game: its reach ends just past a
        // slice's far edge.
        let edge = slice_reach(10).1;
        for nudge in [-2e-3, -1e-4, 0.0, 1e-4, 8e-4, 2e-3] {
            let light = lamp(camera + forward * (edge - 48.0 + nudge), 48.0);
            if let Some(whole) = light_tiles(view_proj, &light, size, tile_size) {
                light_spans(view_proj, &light, camera, whole, size, tile_size);
            }
        }
        // Nor does a light that isn't a number.
        let light = lamp(Vec3::new(f32::NAN, 0.0, 0.0), 10.0);
        light_spans(
            view_proj,
            &light,
            camera,
            ((0, 0), (29, 16)),
            size,
            tile_size,
        );
    }
}

#[cfg(test)]
mod sort_tests {
    use super::*;

    struct Keyed(u64);

    impl crate::MeshSource for Keyed {
        fn key(&self) -> u64 {
            self.0
        }
        fn positions(&self) -> &[[f32; 3]] {
            &[]
        }
        fn normals(&self) -> &[[f32; 3]] {
            &[]
        }
        fn uvs(&self) -> &[[f32; 2]] {
            &[]
        }
        fn indices(&self) -> &[u32] {
            &[]
        }
    }

    /// Keys with every part varying, by a fixed pseudo-random pattern.
    fn keys(count: u32, shader: bool) -> Vec<SortKey> {
        let parts = [
            DrawnPart::Items,
            DrawnPart::Scattered,
            DrawnPart::Terrain,
            DrawnPart::SeeThrough,
        ];
        let meshes = [
            MeshKey::Block,
            MeshKey::Sphere,
            MeshKey::Custom(7),
            MeshKey::Custom(u64::MAX),
            MeshKey::Custom(1 << 40),
        ];
        (0..count)
            .map(|i| {
                let r =
                    |k: u32| (i.wrapping_mul(2_654_435_761).wrapping_add(k * 40_503) >> 7) as usize;
                SortKey {
                    band: (r(1) % 5) as u8,
                    part: parts[r(2) % parts.len()],
                    pipeline: (r(3) % 4) as u32 * 0x1000_0001,
                    mesh: meshes[r(4) % meshes.len()],
                    material: (r(5) % 9) as u32,
                    shader: (shader && i == count / 2).then_some(99),
                    double_sided: r(6) % 2 == 0,
                    casts_shadow: r(7) % 2 == 0,
                    cut_out: r(8) % 2 == 0,
                }
            })
            .collect()
    }

    fn uses_with(meshes: &[Arc<dyn crate::MeshSource>]) -> FrameUses<'_> {
        FrameUses {
            materials: Vec::new(),
            material_of: Vec::new(),
            first_draw: Vec::new(),
            meshes: meshes.iter().collect(),
            surface_shaders: Vec::new(),
        }
    }

    #[test]
    fn packed_keys_sort_draws_as_their_keys_do() {
        let sources: Vec<Arc<dyn crate::MeshSource>> = [7, u64::MAX, 1 << 40]
            .into_iter()
            .map(|key| Arc::new(Keyed(key)) as Arc<dyn crate::MeshSource>)
            .collect();
        let check = |count: u32, shader: bool, uses: &FrameUses| {
            let keys = keys(count, shader);
            // Every other draw, out of order, as the split leaves them.
            let indices: Vec<u32> = (0..count).rev().step_by(2).collect();
            let mut expected: Vec<(SortKey, u32)> = indices
                .iter()
                .map(|&index| (keys[index as usize], index))
                .collect();
            expected.sort_unstable();
            let sorted = sorted_draws(&indices, |index| keys[index as usize], uses);
            assert_eq!(sorted, expected, "{count} draws, a shader {shader}");
        };
        // Enough to be shared among the threads, and a few; with a surface
        // shader the keys themselves are sorted.
        for count in [9, 40_000] {
            for shader in [false, true] {
                check(count, shader, &uses_with(&sources));
            }
        }
        // So are they with a mesh missing from the frame's list.
        check(200, false, &uses_with(&sources[..1]));
    }
}

#[cfg(test)]
mod climate_tests {
    #[test]
    fn bare_crowns_keep_little_snow_off_the_floor() {
        let weather = crate::Weather {
            snow: 1.0,
            ..crate::Weather::default()
        };
        let canopy_share = |season: &crate::Season| super::climate_uniform(&weather, season)[1];
        // In leaf, the Weather's own share under a whole canopy.
        let leafy = crate::Season::default();
        assert!((canopy_share(&leafy) - crate::DEFAULT_SNOW_SHARES[1]).abs() < 1e-6);
        // Bare, most of the open snow reaches the floor.
        let bare = crate::Season {
            bare: 1.0,
            ..crate::Season::default()
        };
        let [open, kept] = crate::DEFAULT_SNOW_SHARES;
        let want = open - (open - kept) * super::BARE_CROWN_KEEPS;
        assert!(
            (canopy_share(&bare) - want).abs() < 1e-6,
            "{}",
            canopy_share(&bare)
        );
        // A season that follows the snow goes bare under it.
        let following = crate::Season {
            follows_snow: 1.0,
            ..crate::Season::default()
        };
        assert!(canopy_share(&following) > 0.8);
        // Shade snow a Climate keeps after the open's melted stays, less
        // the bare crowns' share of it.
        let thawed = crate::Weather {
            snow_shares: [0.0, 0.6],
            ..weather
        };
        assert!((super::climate_uniform(&thawed, &leafy)[1] - 0.6).abs() < 1e-6);
    }
}

#[cfg(test)]
mod grain_tests {
    use super::grain_code;

    fn wood(grain: Option<[f32; 3]>) -> crate::Aging {
        crate::Aging {
            peel: 1.0,
            wood_under: true,
            grain,
            ..crate::Aging::default()
        }
    }

    #[test]
    fn a_grains_way_is_coded_in_whole_degrees_either_way_along_it() {
        let tenths = |half: f32| half * 10.0 * 36400.0;
        // Up a picket 2 units tall: tilted 90 degrees, half its length 1.
        assert_eq!(
            grain_code(&wood(Some([0.0, 1.0, 0.0]))),
            1.0 + 90.0 * 400.0 + tenths(1.0)
        );
        assert_eq!(
            grain_code(&wood(Some([0.0, -2.0, 0.0]))),
            1.0 + 90.0 * 400.0 + tenths(2.0)
        );
        // Level along a rail: its heading round the up axis.
        assert_eq!(grain_code(&wood(Some([3.5, 0.0, 0.0]))), 1.0 + tenths(3.5));
        assert_eq!(grain_code(&wood(Some([0.0, 0.0, 0.5]))), 91.0 + tenths(0.5));
        // A racked rail, 45 degrees up toward +x.
        // (Half its length is 1.41 units: 14 tenths.)
        assert_eq!(
            grain_code(&wood(Some([1.0, 1.0, 0.0]))),
            1.0 + 45.0 * 400.0 + 14.0 * 36400.0
        );
        // Its length is held to 45 units, so the code stays a whole number
        // a float holds exactly.
        assert!(grain_code(&wood(Some([0.0, 1000.0, 0.0]))) < 16_777_216.0);
        // None, nothing to go by, or plaster under the paint.
        assert_eq!(grain_code(&wood(None)), 0.0);
        assert_eq!(grain_code(&wood(Some([0.0; 3]))), 0.0);
        let plaster = crate::Aging {
            wood_under: false,
            ..wood(Some([0.0, 1.0, 0.0]))
        };
        assert_eq!(grain_code(&plaster), 0.0);
    }
}
