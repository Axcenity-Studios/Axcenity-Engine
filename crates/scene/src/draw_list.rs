//! Turns the Instance tree into a draw list for `render`.
//!
//! This is the only place that knows about both Instances and the renderer,
//! which keeps `render` free of engine types. The player and the editor
//! viewport both use it, so they draw a world the same way.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, OnceLock};

use axcenity_assets::{
    AlphaMode, Assets, ChannelTexture, Image, Model, ModelMaterial, Posed, Primitive,
};
use axcenity_core::{
    ClassName, Instance, InstanceId, MATERIAL_VALUE_PREFIX, PartType, TextureChannel, Value, World,
};
use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{
    AmbientLight, Camera, Channel, ChannelMap, Clouds, Cone, DecalRole, DrawItem, DrawList, Fog,
    Light, Material, MeshSource, NormalMap, PointShadows, PostProcessing, ProbeImage, RectArea,
    ReflectionProbe, Shadows, Shape, Sky, SkyImage, SpotShadows, StandIn, TextureMaps,
    TextureSource, WeatherSurface,
};
use axcenity_ui::{Stylesheet, UiInput, UiInteraction, UiLayout};

use crate::graphics_volumes::Look;
use crate::material;
use crate::mesh_cache::{MeshCache, ModelLookup};
use crate::orientation::rotation_from_orientation;
use crate::terrain::TerrainCache;

mod lights;
mod materials;

use lights::*;
pub use lights::{LightMarker, MarkerKind, Mount, keeps_its_place, light_markers, mount_of};
use materials::*;
pub(crate) use materials::{image_texture, srgb, texture};

// A little flat light on top of the sky's, so shadowed corners aren't black.
const AMBIENT: AmbientLight = AmbientLight {
    color: [0.75, 0.85, 1.0],
    intensity: 0.05,
    occlusion: 1.0,
    sky_occlusion: 1.0,
};
/// How much brighter than its color a glowing part is drawn when bloom is
/// on, so it goes past the bloom threshold and glows.
pub(crate) const GLOW_BOOST: f32 = 2.5;

/// Animated MeshParts' posed models, by MeshPart (the host's animators make
/// them). A MeshPart in here is drawn posed; the rest are drawn still.
pub type Poses = HashMap<InstanceId, Arc<Posed>>;

/// The draw list for everything in the Workspace, seen from `camera`.
/// MeshParts' models come from `assets`, loaded the first time they're drawn.
/// Terrains are built from scratch; hosts that draw every frame keep a
/// [`TerrainCache`] and use [`build_draw_list_posed`].
pub fn build_draw_list(world: &World, assets: &Assets, camera: Camera) -> DrawList {
    build_draw_list_posed(
        world,
        assets,
        camera,
        &Poses::new(),
        &mut TerrainCache::for_one_frame(),
    )
}

/// Like [`build_draw_list`], drawing the MeshParts in `poses` as posed, and
/// Terrains with what `terrain` kept from earlier frames.
pub fn build_draw_list_posed(
    world: &World,
    assets: &Assets,
    camera: Camera,
    poses: &Poses,
    terrain: &mut TerrainCache,
) -> DrawList {
    profiling::scope!("build_draw_list");
    let settings = lighting_settings(world, assets, &camera);
    let look = settings.look;
    let glow = if look.post.enabled && look.post.bloom_enabled {
        GLOW_BOOST
    } else {
        1.0
    };
    let aging = terrain.aging.refresh(world);
    let frame = InstanceFrame {
        world,
        assets,
        poses,
        glow,
        blends: &terrain.blends,
        unseen: &terrain.unseen,
        aging,
        label_parts: terrain.label_parts,
    };
    let mut items = Vec::new();
    let mut chunks = Vec::new();
    let mut other = OtherDrawn::default();
    if terrain.draw_cache.enabled() {
        let (cache, streaming) = (&mut terrain.draw_cache, &terrain.streaming);
        cache.add_to(
            &frame,
            streaming,
            &mut terrain.meshes,
            &mut items,
            &mut chunks,
            &mut other,
        );
    } else {
        let mut characters = crate::decals::Characters::default();
        terrain.meshes.start_frame();
        for (id, instance) in world
            .descendants(world.workspace())
            .into_iter()
            // A Tool put away in an Inventory isn't drawn (Phase 45), nor are
            // the parts kept inside a UnionOperation (Phase 50), nor what
            // streaming has unloaded (Phase 80).
            .filter(|&id| !terrain.streaming.is_hidden(id))
            // Nor what the host leaves out (the player's character with
            // its camera inside it).
            .filter(|id| !terrain.unseen.contains(id))
            .filter(|&id| !axcenity_core::csg::out_of_world(world, id))
            .filter_map(|id| Some((id, world.get(id)?)))
        {
            let first = items.len();
            add_instance(
                &frame,
                id,
                instance,
                &mut terrain.meshes,
                &mut characters,
                &mut items,
                &mut other,
            );
            frame
                .blends
                .shift_items(world, id, instance, &mut items[first..]);
        }
        terrain.meshes.end_frame();
    }
    let OtherDrawn {
        mut lights,
        reflection_probes,
        light_probe_volumes,
        decals,
    } = other;

    // Each lamp that casts shadows in a floor plan's room keeps its light
    // in the room but for its openings (`lamp_rooms.rs`).
    terrain.lamp_rooms.refresh(world);
    let lamp_rooms = terrain.lamp_rooms.place(&mut lights);

    // The camera in the player's own head sees the body without it.
    let shadow_only = terrain.own_head.draw(world, assets, &mut items);
    // The ground under each WaterVolume's water, then big water in tiles,
    // finer near the camera.
    terrain.water_ground.attach(world, &mut items);
    crate::water_lod::tile_water(camera.position, &mut items);
    terrain.draw_all(world, assets, &camera, &mut items, &mut chunks);
    let grass = terrain.grass_all(world, assets);

    DrawList {
        sky: look.sky,
        fog: look.fog,
        clouds: settings.clouds,
        weather: crate::weather::settled(world),
        weather_field: None,
        weather_boxes: crate::weather::weather_boxes(world),
        // A host's particles add the rings on water (`Particles::draw`).
        water_ripples: Vec::new(),
        water_wakes: Vec::new(),
        // And what pushes plants aside (`Particles::draw`).
        plant_touches: Vec::new(),
        room_light: None,
        lamp_rooms,
        season: crate::season::season_of(world),
        wind: crate::particles::global_wind(world),
        camera,
        // A desktop camera's; a headset's host sets each eye's.
        view: axcenity_render::View::default(),
        sun: look.sun,
        ambient: settings.ambient,
        shadows: settings.shadows,
        lights,
        post: look.post,
        edges: crate::outlines::edges_of(world),
        grading: look.grading,
        lens: crate::lens::lens_of(world),
        items,
        chunks,
        sprites: Vec::new(),
        particle_emitters: Vec::new(),
        grass,
        decals,
        ui: Vec::new(),
        fonts: assets
            .fonts()
            .iter()
            .map(|file| axcenity_render::UiFont {
                path: file.path.clone(),
                data: file.data.clone(),
            })
            .collect(),
        reflection_probes,
        light_probe_volumes,
        time: 0.0,
        grid: None,
        section: None,
        shadow_only,
    }
}

/// What's the same for every Instance drawn in a frame.
pub(crate) struct InstanceFrame<'a> {
    pub(crate) world: &'a World,
    pub(crate) assets: &'a Assets,
    pub(crate) poses: &'a Poses,
    /// How much brighter than its color a glowing part is drawn.
    pub(crate) glow: f32,
    /// Moving parts drawn between physics steps. [`add_instance`] moves
    /// only lights by them: callers move the draw items they hand on, so
    /// kept items stay where the world has their parts.
    pub(crate) blends: &'a crate::blend::Blends,
    /// What the host leaves out of this frame
    /// ([`TerrainCache::set_unseen`]).
    pub(crate) unseen: &'a rustc_hash::FxHashSet<InstanceId>,
    /// What the world's Weatherings do to the parts they age.
    pub(crate) aging: &'a crate::aging::AgingScopes,
    /// Every part's items get its ID ([`TerrainCache::label_parts`]).
    pub(crate) label_parts: bool,
}

/// What a frame's Instances add to the draw list besides draw items.
#[derive(Default)]
pub(crate) struct OtherDrawn {
    pub(crate) lights: Vec<Light>,
    pub(crate) reflection_probes: Vec<ReflectionProbe>,
    pub(crate) light_probe_volumes: Vec<axcenity_render::LightProbeVolume>,
    pub(crate) decals: Vec<axcenity_render::Decal>,
}

/// Adds what `instance` draws to the frame: its draw items to `items`, and
/// anything else to `other`. Everything that decides how an Instance is
/// drawn is here, so a frame built from scratch and one using the
/// [`DrawCache`](crate::retained::DrawCache) can't draw it differently.
pub(crate) fn add_instance(
    frame: &InstanceFrame<'_>,
    id: InstanceId,
    instance: &Instance,
    meshes: &mut MeshCache,
    characters: &mut crate::decals::Characters,
    items: &mut Vec<DrawItem>,
    other: &mut OtherDrawn,
) {
    let InstanceFrame {
        world,
        assets,
        poses,
        glow,
        blends,
        unseen: _,
        aging,
        label_parts,
    } = *frame;
    let first_item = items.len();
    match instance.class() {
        ClassName::Decal => {
            let part = instance.parent().and_then(|parent| world.get(parent));
            items.extend(
                part.and_then(|part| crate::decals::face_decal_item(id, instance, part, assets)),
            );
        }
        ClassName::ProjectedDecal => {
            other
                .decals
                .extend(crate::decals::projected_decal(instance, assets));
        }
        _ if axcenity_core::csg::uses_model(instance) => {
            let posed = poses.get(&id);
            mesh_part_draw_items(world, id, instance, assets, posed, meshes, items)
        }
        class if class.is_light() => {
            let first = other.lights.len();
            other.lights.extend(light_of(world, instance));
            let carried = lights::carried(world, id);
            for light in &mut other.lights[first..] {
                light.id = id.to_bits();
                light.carried = carried;
            }
            blends.shift_lights(world, id, instance, &mut other.lights[first..]);
        }
        ClassName::ReflectionProbe => other
            .reflection_probes
            .extend(reflection_probe_of(world, instance, assets)),
        ClassName::LightProbeVolume => {
            other
                .light_probe_volumes
                .extend(crate::light_probes::light_probe_volume_of(
                    world, instance, assets,
                ))
        }
        // Drawn chunk by chunk, by the terrain cache.
        ClassName::Terrain => {}
        // Water to its top, whatever its Shape (advanced physics AP1a).
        ClassName::WaterVolume => items.extend(crate::terrain_water::volume_item(instance)),
        class if class.is_joint() => items.extend(crate::constraints::draw_items(world, instance)),
        // Its points from physics, or its curve at rest (AP6).
        ClassName::Rope => crate::ropes::draw_items(world, id, instance, assets, meshes, items),
        ClassName::Cloth => crate::cloths::draw_items(world, id, instance, items),
        _ => {
            if let Some(mut item) = part_draw_item(world, instance, assets, glow) {
                if let Some(extra) = fixture_glow(world, instance) {
                    for (channel, added) in item.material.emissive.iter_mut().zip(extra) {
                        *channel = (*channel + added).min(4.0);
                    }
                }
                // A capsule is a cylinder and a ball at each end.
                let shape = instance.property("Shape").and_then(Value::as_part_type);
                if shape == Some(PartType::Capsule) {
                    for (piece, transform) in part_pieces(PartType::Capsule, item.transform) {
                        items.push(DrawItem {
                            shape: built_in_shape(piece),
                            transform,
                            ..item.clone()
                        });
                    }
                } else {
                    items.push(item);
                }
            }
        }
    }
    // A part with a SurfacePaint is drawn with its layers over its look.
    let painted = if items.len() > first_item && instance.class().is_base_part() {
        crate::surface_paint::paint_part(world, assets, id, &mut items[first_item..])
    } else {
        None
    };
    // What a Weathering ages gets its moss, rust and grime.
    if items.len() > first_item && aging.any() {
        let made_of = model_made_of(instance, assets, meshes);
        aging.apply(
            world,
            id,
            instance,
            made_of,
            &mut items[first_item..],
            painted.as_deref(),
        );
    }
    // A character's parts are marked, so projected decals that ignore
    // characters leave them bare. A plain Part of one is given an ID too
    // (each piece of a capsule its own, [`item_ids`]), so a headset can
    // leave its wearer's own body out of their eyes.
    if items.len() > first_item && instance.class().is_base_part() && characters.contains(world, id)
    {
        for (piece, item) in items[first_item..].iter_mut().enumerate() {
            item.decal_role = DecalRole::Character;
            if item.id == 0 {
                item.id = piece_id(id, piece);
            }
        }
    } else if label_parts && instance.class().is_base_part() {
        for (piece, item) in items[first_item..].iter_mut().enumerate() {
            if item.id == 0 {
                item.id = piece_id(id, piece);
            }
        }
    }
}

/// Builds the shared scene list and lays out its UI for a physical-pixel viewport.
pub fn build_draw_list_with_ui(
    world: &World,
    assets: &Assets,
    camera: Camera,
    viewport_size: (u32, u32),
    stylesheets: &[Stylesheet],
) -> DrawList {
    build_draw_list_with_ui_interaction(
        world,
        assets,
        camera,
        viewport_size,
        stylesheets,
        UiFrame {
            interaction: &mut UiInteraction::default(),
            input: UiInput::default(),
            seconds: 0.0,
            seen_from: None,
        },
        &Poses::new(),
        &mut TerrainCache::for_one_frame(),
    )
    .0
}

/// One frame of the UI: the host's [`UiInteraction`], the pointer and
/// keyboard this frame, and how long the frame was, in seconds.
pub struct UiFrame<'a> {
    pub interaction: &'a mut UiInteraction,
    pub input: UiInput,
    pub seconds: f32,
    /// The camera UI standing over things in the world (BillboardGuis)
    /// is placed from, when it isn't the scene's: in a headset the
    /// screen is a panel in the world, seen from the wearer's head.
    pub seen_from: Option<Camera>,
}

/// Builds a scene and interactive UI layout for the pointer, held button
/// and focused text box in `ui`, with `poses` drawn posed. The UI's
/// transitions move on by `ui.seconds`.
#[allow(clippy::too_many_arguments)] // Each is a different input to the frame.
pub fn build_draw_list_with_ui_interaction(
    world: &World,
    assets: &Assets,
    camera: Camera,
    viewport_size: (u32, u32),
    stylesheets: &[Stylesheet],
    ui: UiFrame<'_>,
    poses: &Poses,
    terrain: &mut TerrainCache,
) -> (DrawList, UiLayout) {
    let mut list = build_draw_list_posed(world, assets, camera, poses, terrain);
    profiling::scope!("UiInteraction::layout");
    let layout = ui.interaction.layout(
        world,
        viewport_size,
        stylesheets,
        ui.input,
        Some(ui.seen_from.as_ref().unwrap_or(&camera)),
        ui.seconds,
    );
    list.ui = layout.draw_items.clone();
    attach_ui_textures(&mut list.ui, assets);
    (list, layout)
}

/// How big a hairstyle with strands counts on screen when its level of
/// detail is picked: half its size, so with the renderer's thresholds
/// (0.3, 0.12 and 0.05 of `screen_size`) a human's hairstyle draws every
/// strand only while its head is over about 370 pixels across in a picture
/// 1080 high, its thin locks ([`Primitive::strands`]'s second copy) down to
/// about 145, the farther locks down to about 60, and its own mesh below
/// that (a third person camera 12 back: about 35). Unscaled, 22,000 strands
/// a few hundredths of a pixel wide drew at a head of 170 pixels, costing
/// 0.9 ms and blending into the mesh (PC pictures, 2026-12-24).
const STRAND_LEVELS: f32 = 0.5;

/// The radius (units) of a short hairstyle's ball on a human, which
/// [`STRAND_LEVELS`]'s head sizes are for.
const STRAND_HAIR_RADIUS: f32 = 0.48;

/// The level-of-detail bias of a hairstyle with strands drawn with
/// `transform`: [`STRAND_LEVELS`], and less for a bigger one (long hair's
/// ball reaches the waist), so a hairstyle picks its strands by how far
/// away it is, not how big it is, since a strand is as thin on screen
/// either way. Long hair at Paul's over-the-shoulder size drew every
/// strand (2.6 ms) where short hair drew its locks (2026-12-24).
fn strand_levels(transform: Mat4) -> f32 {
    let radius = (transform.x_axis.truncate().length_squared()
        + transform.y_axis.truncate().length_squared()
        + transform.z_axis.truncate().length_squared())
    .sqrt()
        * 0.5;
    STRAND_LEVELS * (STRAND_HAIR_RADIUS / radius.max(1e-6)).min(1.0)
}

/// Where a light shines from: just above the parent part, so the part's own
/// top and the things around it are lit. A light at the part's center sits
/// inside the mesh, and the outer faces point away from it.
fn light_origin(transform: Mat4) -> Vec3 {
    let (scale, rotation, position) = transform.to_scale_rotation_translation();
    position + rotation * Vec3::Y * (scale.y.abs() * 0.5 + 0.05)
}

/// How far along a spot light's beam (or one of a point light's shadow
/// faces' directions) from `origin` its own part (placed by `transform`)
/// reaches, plus a little: shadows start there, so the part the light sits
/// on doesn't shade the whole beam. 0 when the beam points away from the
/// part.
fn shadow_near(transform: Mat4, origin: Vec3, direction: Vec3) -> f32 {
    let direction = direction.normalize_or_zero();
    let farthest = (0..8)
        .map(|corner| {
            let half = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
            let corner = transform.transform_point3(Vec3::new(half(1), half(2), half(4)));
            (corner - origin).dot(direction)
        })
        .fold(0.0_f32, f32::max);
    if farthest > 0.0 { farthest + 0.05 } else { 0.0 }
}

/// Color added to a part that contains a switched-on light, so the fixture
/// itself is visible and not only the surfaces it happens to reach.
fn fixture_glow(world: &World, instance: &Instance) -> Option<[f32; 3]> {
    let mut glow = [0.0_f32; 3];
    let mut any = false;
    for child_id in instance.children() {
        let Some(light) = world.get(*child_id) else {
            continue;
        };
        // One that keeps its own place on the part (a headlight on a
        // car's body) doesn't light the whole part up.
        if !light.class().is_light() || lights::keeps_its_place(light) {
            continue;
        }
        if light.property("Enabled").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let Some(color) = axcenity_core::photometry::lamp_color(light) else {
            continue;
        };
        let brightness = axcenity_core::photometry::lamp_brightness(
            axcenity_core::photometry::LightUnits::of(world),
            light,
        )
        .unwrap_or(1.0) as f32;
        let scale = (brightness * 0.35).clamp(0.2, 1.5);
        glow[0] += color.r * scale;
        glow[1] += color.g * scale;
        glow[2] += color.b * scale;
        any = true;
    }
    any.then_some(glow)
}

/// Fills in UI image textures from project files. Paths that fail to load
/// are reported by [`Assets`](axcenity_assets::Assets) and those images are
/// not drawn.
pub fn attach_ui_textures(items: &mut [axcenity_render::UiDrawItem], assets: &Assets) {
    for item in items {
        let axcenity_render::UiDrawItem::Image(image) = item else {
            continue;
        };
        if image.texture.is_some() || image.path.is_empty() {
            continue;
        }
        image.texture = assets
            .texture(&image.path)
            .map(|image| Arc::new(ImageTexture(image)) as Arc<dyn axcenity_render::TextureSource>);
    }
}

/// A Part's shape and the transform that places its 1×1×1 mesh in the world,
/// or `None` for anything that isn't a part. Drawing and picking both use
/// this, so a click hits exactly what's drawn. A MeshPart counts as a Block:
/// its model fills that box, and it's picked and outlined by the box.
pub(crate) fn part_placement(instance: &Instance) -> Option<(PartType, Mat4)> {
    let vector = |name| {
        let v = instance.property(name).and_then(Value::as_vector3)?;
        Some(Vec3::new(v.x, v.y, v.z))
    };
    // Only parts have a Shape (or are MeshParts), so anything else stops here.
    let shape = if axcenity_core::csg::uses_model(instance) {
        PartType::Block
    } else {
        instance.property("Shape").and_then(Value::as_part_type)?
    };
    let orientation = instance
        .property("Orientation")
        .and_then(Value::as_vector3)?;
    let transform = Mat4::from_scale_rotation_translation(
        mesh_scale(shape, vector("Size")?),
        rotation_from_orientation(orientation),
        vector("Position")?,
    );
    Some((shape, transform))
}

/// The built-in mesh drawn for a part shape (a capsule's middle).
fn built_in_shape(shape: PartType) -> Shape {
    match shape {
        PartType::Block => Shape::Block,
        PartType::Ball => Shape::Sphere,
        PartType::Cylinder | PartType::Capsule => Shape::Cylinder,
        PartType::Wedge => Shape::Wedge,
        PartType::CornerWedge => Shape::CornerWedge,
    }
}

/// The shapes a part of `shape` placed by `transform` (from
/// [`part_placement`]) is made of, each with its own transform: the part
/// itself, or for a capsule, the cylinder between its round ends and a
/// ball at each end. Drawing and picking both use these.
pub(crate) fn part_pieces(shape: PartType, transform: Mat4) -> Vec<(PartType, Mat4)> {
    if shape != PartType::Capsule {
        return vec![(shape, transform)];
    }
    // The capsule's box is its length along X by its diameter twice, so in
    // the 1×1×1 mesh's space the ends are `reach` from the middle.
    let length = transform.x_axis.truncate().length();
    let diameter = transform.y_axis.truncate().length();
    if !(length > 0.0 && diameter > 0.0) {
        return vec![(PartType::Cylinder, transform)];
    }
    let reach = ((length - diameter) / 2.0).max(0.0) / length;
    let ball = diameter / length;
    let mut pieces = vec![(
        PartType::Cylinder,
        transform * Mat4::from_scale(Vec3::new(2.0 * reach, 1.0, 1.0)),
    )];
    for end in [-reach, reach] {
        pieces.push((
            PartType::Ball,
            transform
                * Mat4::from_translation(Vec3::new(end, 0.0, 0.0))
                * Mat4::from_scale(Vec3::new(ball, 1.0, 1.0)),
        ));
    }
    pieces
}

/// The built-in Material every piece of a MeshPart's model names, if they
/// all name one (a floor plan's swept trim, a roof covering's caps, a
/// Sketch's Extrude): what it's made of, for Weathering.
fn model_made_of(
    instance: &Instance,
    assets: &Assets,
    meshes: &mut MeshCache,
) -> Option<axcenity_core::Material> {
    if !instance.class().has_model() {
        return None;
    }
    let mesh_id = instance.property("MeshId").and_then(Value::as_str)?;
    let ModelLookup::Ready(model, _) = meshes.models.get(assets, mesh_id) else {
        return None;
    };
    let mut names = model
        .primitives
        .iter()
        .map(|primitive| axcenity_core::Material::of_model_material(&primitive.material.name));
    let first = names.next()??;
    names.all(|name| name == Some(first)).then_some(first)
}

/// Whether a Part or MeshPart casts a sun shadow: its `CastShadow`, on
/// unless it's been turned off.
/// How far from the camera a MeshPart is drawn (0: at any distance): the
/// nearer of its model's own distance (`model`, a finish's relief,
/// `Model::drawn_within`) and the part's `DrawDistance` (grass on a
/// cliff's turf, drawn as far as the ground's grass and no farther), where
/// either is over 0.
fn drawn_within(model: f32, instance: &Instance) -> f32 {
    let part = instance
        .property("DrawDistance")
        .and_then(Value::as_number)
        .filter(|distance| distance.is_finite() && *distance > 0.0)
        .map_or(0.0, |distance| distance as f32);
    match (model > 0.0, part > 0.0) {
        (true, true) => model.min(part),
        (true, false) => model,
        _ => part,
    }
}

fn casts_shadow(instance: &Instance) -> bool {
    instance.property("CastShadow").and_then(Value::as_bool) != Some(false)
}

/// Whether rain and snow reach a part's own surface: its `WeatherSurface`,
/// Auto unless it's been painted Interior, Exterior or SnowBank.
fn weather_surface(instance: &Instance) -> WeatherSurface {
    match instance.property("WeatherSurface") {
        Some(Value::EnumItem(item)) => match item.item.as_str() {
            "Interior" => WeatherSurface::Interior,
            "Exterior" => WeatherSurface::Exterior,
            "SnowBank" => WeatherSurface::SnowBank,
            _ => WeatherSurface::Auto,
        },
        _ => WeatherSurface::Auto,
    }
}

/// How far up from the ground a terrain a part stands in blends over it,
/// in units: its `TerrainBlend`, 0 (none) unless it's a positive number.
fn terrain_blend(instance: &Instance) -> f32 {
    instance
        .property("TerrainBlend")
        .and_then(Value::as_number)
        .filter(|height| height.is_finite() && *height > 0.0)
        .map_or(0.0, |height| height as f32)
}

/// The draw item for a Part, or `None` for any other class. `glow` is how
/// much brighter than its color a glowing part is drawn. A SurfaceAppearance
/// inside the part replaces its flat color with that appearance's maps;
/// without one, a `MaterialVariant` replaces its Material (and its
/// Metalness, Roughness and Emission), tinted by its Color.
/// How a NegateOperation is drawn: pink, and half see-through.
const NEGATE_COLOR: [f32; 3] = [1.0, 0.4, 0.7];
const NEGATE_OPACITY: f32 = 0.5;

fn part_draw_item(
    world: &World,
    instance: &Instance,
    assets: &Assets,
    glow: f32,
) -> Option<DrawItem> {
    let number = |name| instance.property(name).and_then(Value::as_number);
    let (shape, transform) = part_placement(instance)?;
    let color = instance.property("Color").and_then(Value::as_color3)?;
    let kind = instance.property("Material").and_then(Value::as_material)?;
    let appearance = instance.children().iter().find_map(|&id| {
        let child = world.get(id)?;
        (child.class() == ClassName::SurfaceAppearance).then_some(child)
    });
    let variant = match appearance {
        Some(_) => None,
        None => material::variant_of(instance, assets),
    };

    // A NegateOperation shows pink and see-through (Phase 50).
    let negated = instance.class() == ClassName::NegateOperation;
    let color = if negated {
        NEGATE_COLOR
    } else {
        [color.r, color.g, color.b]
    };
    let sway = variant
        .as_ref()
        .and_then(|standard| material::variant_sway(standard, transform));
    let blueprint = appearance
        .is_none()
        .then(|| material::blueprint_of(instance, assets))
        .flatten();
    let material = match (appearance, variant) {
        (None, _) if blueprint.is_some() => Material {
            base_color: color,
            base_color_texture: blueprint.as_ref().map(texture),
            metalness: 0.0,
            roughness: BLUEPRINT_ROUGHNESS,
            emissive: added_glow(instance),
            opacity: visibility(instance),
            ..Material::default()
        },
        (None, Some(standard)) => {
            let mut material = material::variant_material(&standard, assets);
            material.base_color = std::array::from_fn(|i| material.base_color[i] * color[i]);
            material.opacity *= visibility(instance);
            material
        }
        (appearance, _) => preset_material(instance, appearance, assets, kind, color, glow)?,
    };
    let mut material = material;
    materials::turn_by_property(&mut material, instance);
    material.terrain_blend = terrain_blend(instance);
    if negated {
        material.opacity *= NEGATE_OPACITY;
    }
    if material.opacity <= 0.0 {
        return None;
    }
    let uv_tile = if has_texture_maps(&material) {
        let tile = number("TileSize").unwrap_or(8.0);
        if tile.is_finite() && tile > 0.0 {
            tile as f32
        } else {
            0.0
        }
    } else {
        0.0
    };
    materials::slide_by_property(&mut material, instance, uv_tile);
    // Water is the top of the part's box, cut fine enough to make waves.
    let shape = if material.water.is_some() {
        Shape::Mesh(axcenity_render::water_surface())
    } else {
        built_in_shape(shape)
    };
    Some(DrawItem {
        lod_bias: 1.0,
        shape,
        transform,
        material,
        uv_tile,
        casts_shadow: casts_shadow(instance),
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway,
        decal_role: Default::default(),
        weather: weather_surface(instance),
    })
}

/// How rough the editor's blueprint texture is drawn.
const BLUEPRINT_ROUGHNESS: f32 = 0.8;

/// The light a part's `Emission` and `EmissiveColor` give off.
fn added_glow(instance: &Instance) -> [f32; 3] {
    let emission = instance
        .property("Emission")
        .and_then(Value::as_number)
        .unwrap_or(0.0)
        .max(0.0) as f32;
    match instance
        .property("EmissiveColor")
        .and_then(Value::as_color3)
    {
        Some(tint) if emission > 0.0 => [tint.r, tint.g, tint.b].map(|c| c * emission),
        _ => [0.0; 3],
    }
}

/// A MeshPart's draw items, one per part of its model, each with the
/// model's own material, or its `MaterialVariant` in place of them all, or
/// with the maps of the SurfaceAppearance inside it for that material. While its model
/// is still loading, nothing is drawn for it. With no model at all (no
/// `MeshId` yet, or one that can't be loaded), it's drawn as a plain grey
/// box, so it can still be seen and picked. With `posed` (a pose of its model), the model is
/// drawn in that pose.
fn mesh_part_draw_items(
    world: &World,
    id: InstanceId,
    instance: &Instance,
    assets: &Assets,
    posed: Option<&Arc<Posed>>,
    meshes: &mut MeshCache,
    items: &mut Vec<DrawItem>,
) {
    let Some((_, transform)) = part_placement(instance) else {
        return;
    };
    let visible = visibility(instance);
    if visible <= 0.0 {
        return;
    }
    let first = items.len();
    let mesh_id = instance
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (model, pieces) = match meshes.models.get(assets, mesh_id) {
        ModelLookup::Ready(model, pieces) => (model, pieces),
        ModelLookup::Loading => return,
        // A model made in memory that's been let go (what made it made it
        // again) comes back made again: nothing shows meanwhile, never a
        // box where a road or a building was.
        ModelLookup::Failed if mesh_id.starts_with(":runtime/") => return,
        ModelLookup::Failed => {
            items.push(DrawItem {
                lod_bias: 1.0,
                shape: Shape::Block,
                transform,
                material: Material::default(),
                uv_tile: 0.0,
                casts_shadow: casts_shadow(instance),
                id: 0,
                cull_distance: 0.0,
                skin: None,
                sway: None,
                decal_role: Default::default(),
                weather: weather_surface(instance),
            });
            return;
        }
    };
    let appearances: Vec<&Instance> = instance
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|child| child.class() == ClassName::SurfaceAppearance)
        .collect();
    let variant = material::variant_of(instance, assets);
    let sway = variant
        .as_ref()
        .and_then(|standard| material::variant_sway(standard, transform));
    // A UnionOperation with UsePartColor is drawn all in its Color.
    let whole_color = (instance.property("UsePartColor").and_then(Value::as_bool) == Some(true))
        .then(|| instance.property("Color").and_then(Value::as_color3))
        .flatten()
        .map(|color| [color.r, color.g, color.b]);
    // A pose of another model (the MeshId just changed) isn't used. Every
    // part of the model moves with the pose's joints, on the GPU.
    // A model with blend shapes the file leans toward, and nothing posing
    // it, is drawn leaning toward them.
    let skin = posed
        .filter(|posed| posed.model_key == model.key())
        .map(|posed| meshes.skins.get(id, posed, model))
        .or_else(|| meshes.skins.rest(model));
    // A character's material values (attributes named `Mat_…`).
    let has_values = instance
        .attributes()
        .range::<str, _>((
            std::ops::Bound::Included(MATERIAL_VALUE_PREFIX),
            std::ops::Bound::Unbounded,
        ))
        .next()
        .is_some_and(|(name, _)| name.starts_with(MATERIAL_VALUE_PREFIX));
    // How far it's drawn: the nearer of its `DrawDistance` and its model's
    // own (`Model::drawn_within`), where either is set.
    let cull_distance = drawn_within(model.drawn_within, instance);
    // Its `DetailScale` keeps finer levels of detail farther (E6).
    let lod_bias = instance
        .property("DetailScale")
        .and_then(Value::as_number)
        .filter(|scale| scale.is_finite())
        .map_or(1.0, |scale| scale.max(0.0) as f32);
    // The model's meshes and file materials are made once and shared by
    // every MeshPart showing it, frame after frame (I8).
    for (primitive, piece) in model.primitives.iter().zip(pieces) {
        let appearance = appearances.iter().find(|appearance| {
            appearance.property("MaterialName").and_then(Value::as_str)
                == Some(primitive.material.name.as_str())
        });
        let mut material = match (appearance, &variant) {
            (Some(appearance), _) => surface_material(&primitive.material, appearance, assets),
            (None, Some(standard)) => material::variant_material(standard, assets),
            (None, None) => {
                let mut material = piece.material.clone();
                // A made-up model's material may name a built-in look (a
                // Sketch's Extrude): its maps, as a Part of it has.
                if let Some(surface) =
                    axcenity_core::Material::of_model_material(&primitive.material.name)
                        .and_then(crate::surfaces::of)
                {
                    surface.apply(&mut material);
                }
                material
            }
        };
        if let Some(color) = whole_color {
            material.base_color = color;
            material.base_color_texture = None;
        }
        materials::turn_by_property(&mut material, instance);
        if has_values {
            // A SurfaceAppearance has already replaced every map.
            if appearance.is_none() {
                material::colour_map(&mut material, instance, &primitive.material.name, assets);
            }
            material::modulate(&mut material, instance, &primitive.material.name);
        }
        items.push(DrawItem {
            lod_bias: match primitive.strands.is_empty() {
                true => lod_bias,
                false => lod_bias * strand_levels(transform),
            },
            shape: piece.shape.clone(),
            transform,
            material,
            uv_tile: 0.0,
            casts_shadow: casts_shadow(instance),
            id: draw_id(id),
            cull_distance,
            skin: skin.clone(),
            sway: match &variant {
                Some(_) => sway,
                None => material::model_sway(&primitive.material, transform),
            },
            decal_role: Default::default(),
            weather: weather_surface(instance),
        });
    }
    // A garment simulated as cloth (`ClothSimulation`) is drawn where the
    // simulation left its corners, in the world, instead of skinned.
    if let Some(shape) = world.soft_shape(id)
        && shape.columns == 0
        && shape.points.len()
            == model
                .primitives
                .iter()
                .map(|p| p.positions.len())
                .sum::<usize>()
        && items.len() - first == model.primitives.len()
    {
        let mut start = 0;
        for (index, (primitive, item)) in
            model.primitives.iter().zip(&mut items[first..]).enumerate()
        {
            let end = start + primitive.positions.len();
            let skinned = crate::garment_cloth::posed_primitive(posed.map(|p| &**p), model, index);
            let mesh = crate::garment_cloth::mesh(
                primitive,
                &shape.points[start..end],
                skinned,
                transform,
            );
            item.shape = Shape::Mesh(Arc::new(crate::ropes::RopeMesh {
                key: draw_id(("garment-cloth", id.to_bits(), index)),
                version: shape.version.max(1),
                mesh,
            }));
            item.transform = Mat4::IDENTITY;
            item.skin = None;
            item.sway = None;
            start = end;
        }
    }
    // A negated MeshPart or union shows pink and see-through, as a
    // negated Part does (Phase 50).
    let negated = instance.class() == ClassName::NegateOperation;
    let blend = terrain_blend(instance);
    for item in &mut items[first..] {
        item.material.terrain_blend = blend;
        if negated {
            item.material = Material {
                base_color: NEGATE_COLOR,
                opacity: NEGATE_OPACITY,
                roughness: 0.5,
                ..Material::default()
            };
            item.sway = None;
        }
        item.material.opacity *= visible;
    }
}

/// How much of a part shows: 1 minus its `Transparency`, from 0 to 1.
fn visibility(instance: &Instance) -> f32 {
    let transparency = instance
        .property("Transparency")
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32;
    (1.0 - transparency).clamp(0.0, 1.0)
}

/// A model's primitives at `transform`, using the file's own materials.
/// `id` is the same for the same thing each frame (see [`DrawItem::id`]),
/// and `cull_distance` is how far away it's still drawn (0 for always).
pub(crate) fn push_model(
    pieces: &[ModelPiece],
    transform: Mat4,
    id: u64,
    cull_distance: f32,
    casts_shadow: bool,
    items: &mut Vec<DrawItem>,
) {
    for piece in pieces {
        items.push(DrawItem {
            lod_bias: 1.0,
            shape: piece.shape.clone(),
            transform,
            material: piece.material.clone(),
            uv_tile: 0.0,
            casts_shadow,
            id,
            cull_distance,
            skin: None,
            sway: material::box_sway(piece.sway, piece.flutter, piece.hangs, transform),
            decal_role: Default::default(),
            weather: Default::default(),
        });
    }
}

/// What every placed copy of one primitive of a model shares. A forest
/// paints tens of thousands of copies of a few models, so this is worked
/// out once a frame per model rather than once per copy.
pub(crate) struct ModelPiece {
    pub(crate) shape: Shape,
    material: Material,
    sway: f32,
    flutter: f32,
    hangs: bool,
}

impl ModelPiece {
    /// The piece drawn at `transform` in its file's own material, with
    /// nothing else of a MeshPart's (a rope's `LinkMesh`).
    pub(crate) fn item(&self, transform: Mat4, id: u64) -> DrawItem {
        DrawItem {
            lod_bias: 1.0,
            shape: self.shape.clone(),
            transform,
            material: self.material.clone(),
            uv_tile: 0.0,
            casts_shadow: true,
            id,
            cull_distance: 0.0,
            skin: None,
            sway: None,
            decal_role: Default::default(),
            weather: Default::default(),
        }
    }
}

/// The [`ModelPiece`]s of `model`, one per primitive.
pub(crate) fn model_pieces(model: &Arc<Model>) -> Vec<ModelPiece> {
    let stand_ins = stand_ins(model);
    model
        .primitives
        .iter()
        .zip(stand_ins)
        .enumerate()
        .map(|(index, (primitive, stand_in))| ModelPiece {
            shape: Shape::Mesh(Arc::new(ModelMesh::new(model, index, stand_in))),
            material: model_material(&primitive.material),
            sway: primitive.material.sway,
            flutter: primitive.material.flutter,
            hangs: primitive.material.hangs,
        })
        .collect()
}

/// The [`DrawItem::id`] of an Instance's items (a MeshPart's every
/// primitive shares it), for asking the renderer about them (the editor's
/// LOD inspector: `TextureRenderer::lod_level_of`, `preview_lod`).
pub fn item_id(id: InstanceId) -> u64 {
    draw_id(id)
}

/// The box an Instance fills in the world, as the transform that places a
/// 1×1×1 cube round its middle: a part's own (as it's drawn and picked),
/// or for anything else the box round every part inside it, square to the
/// world. `None` with no parts.
pub fn instance_box(world: &World, id: InstanceId) -> Option<Mat4> {
    let instance = world.get(id)?;
    if let Some((_, transform)) = part_placement(instance) {
        return Some(transform);
    }
    let (low, high) = world
        .descendants_iter(id)
        .filter_map(|part| part_placement(world.get(part)?))
        .flat_map(|(_, transform)| {
            (0..8).map(move |corner| {
                let half = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
                transform.transform_point3(Vec3::new(half(1), half(2), half(4)))
            })
        })
        .fold(None, |bounds: Option<(Vec3, Vec3)>, p| {
            Some(bounds.map_or((p, p), |(low, high)| (low.min(p), high.max(p))))
        })?;
    Some(Mat4::from_scale_rotation_translation(
        (high - low).max(Vec3::splat(1e-4)),
        Default::default(),
        (low + high) / 2.0,
    ))
}

/// Every [`DrawItem::id`] a part of a character can be drawn with: its
/// own ([`item_id`]), and those of a capsule's other pieces.
pub fn item_ids(id: InstanceId) -> [u64; 3] {
    [piece_id(id, 0), piece_id(id, 1), piece_id(id, 2)]
}

/// The ID of piece `piece` of `id`'s drawing: the first is the part's own.
fn piece_id(id: InstanceId, piece: usize) -> u64 {
    if piece == 0 {
        draw_id(id)
    } else {
        draw_id((id, piece))
    }
}

/// A [`DrawItem::id`] for `thing`: the same for the same thing, and never
/// 0 (which is none).
pub(crate) fn draw_id(thing: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    thing.hash(&mut hasher);
    hasher.finish().max(1)
}

/// What stands in for one of a model's primitives far away
/// ([`MeshSource::stand_in`]), from its `_PROXY` objects ([`Model::proxy`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StandInOf {
    /// It has none: the model has no stand-in.
    Own,
    /// The stand-in primitive at this index of [`Model::proxy`].
    Proxy(usize),
    /// Another primitive's stand-in covers it; this one of [`Model::proxy`]
    /// says when that's on the GPU.
    Covered(usize),
}

/// What stands in for each of `model`'s primitives. A stand-in stands in
/// for the whole model: each of its primitives takes the place of the
/// first primitive with the same material (a tree's `Bark` and `Leaves`),
/// one without a match the first primitive left, and the primitives left
/// after that are covered (a tree's `TrunkBase`, joined to its stand-in's
/// bark). A stand-in primitive with no primitive left is not used.
fn stand_ins(model: &Model) -> Vec<StandInOf> {
    if model.proxy.is_empty() {
        return vec![StandInOf::Own; model.primitives.len()];
    }
    let mut of: Vec<Option<usize>> = vec![None; model.primitives.len()];
    let mut unmatched = Vec::new();
    for (index, proxy) in model.proxy.iter().enumerate() {
        let matching = model
            .primitives
            .iter()
            .enumerate()
            .position(|(at, primitive)| {
                of[at].is_none() && primitive.material.name == proxy.material.name
            });
        match matching {
            Some(at) => of[at] = Some(index),
            None => unmatched.push(index),
        }
    }
    for index in unmatched {
        if let Some(at) = of.iter().position(Option::is_none) {
            of[at] = Some(index);
        }
    }
    of.into_iter()
        .map(|proxy| proxy.map_or(StandInOf::Covered(0), StandInOf::Proxy))
        .collect()
}

/// One primitive of a model at one level of detail, or one of its stand-in
/// primitives, handed to the renderer without copying it.
struct ModelMesh {
    model: Arc<Model>,
    /// Its place in [`Model::primitives`], or in [`Model::proxy`] for a
    /// stand-in.
    index: usize,
    stand_in_primitive: bool,
    /// Which of its levels: for a hairstyle, first its strands (all of
    /// them, then thin locks, then wider ones, `Primitive::strands`), then the primitive
    /// itself and then its simpler copies.
    level: usize,
    /// Its simpler copies, each made the first time it's drawn and kept:
    /// the renderer asks for one per draw.
    copies: Vec<OnceLock<Arc<dyn MeshSource>>>,
    /// What stands in for it, made the first time it's asked for and kept.
    stand_in: (StandInOf, OnceLock<Arc<dyn MeshSource>>),
    /// Its shapes' normal changes as drawing adds them
    /// (`axcenity_assets::drawn_morph_normals`), worked out the first time
    /// they're asked for and kept.
    drawn_normals: OnceLock<Vec<Vec<[f32; 3]>>>,
}

impl ModelMesh {
    fn new(model: &Arc<Model>, index: usize, stand_in: StandInOf) -> Self {
        Self {
            model: model.clone(),
            index,
            stand_in_primitive: false,
            level: 0,
            copies: (0..model.primitives[index].lods.len() + model.primitives[index].strands.len())
                .map(|_| OnceLock::new())
                .collect(),
            stand_in: (stand_in, OnceLock::new()),
            drawn_normals: OnceLock::new(),
        }
    }

    /// The primitive at its full detail.
    fn full(&self) -> &Primitive {
        if self.stand_in_primitive {
            &self.model.proxy[self.index]
        } else {
            &self.model.primitives[self.index]
        }
    }

    fn primitive(&self) -> &Primitive {
        let full = self.full();
        let strands = full.strands.len();
        match self.level {
            level if level < strands => &full.strands[level],
            level if level == strands => full,
            level => &full.lods[level - strands - 1],
        }
    }
}

impl MeshSource for ModelMesh {
    fn key(&self) -> u64 {
        self.primitive().key()
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.primitive().positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.primitive().normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.primitive().uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.primitive().tangents
    }
    fn indices(&self) -> &[u32] {
        &self.primitive().indices
    }
    fn native_size(&self) -> [f32; 3] {
        self.model.size
    }
    fn foliage(&self) -> &[[f32; 4]] {
        // Only a material that says so packs a plant's data in its colours
        // (the primitive's own: a simpler copy's is the same).
        if self.full().material.foliage_data {
            &self.primitive().colors
        } else {
            &[]
        }
    }
    fn lowness(&self) -> &[[f32; 4]] {
        // Likewise, only a material that says so marks where water gathers
        // in its colours.
        if self.full().material.lowness_data {
            &self.primitive().colors
        } else {
            &[]
        }
    }
    fn skin_joints(&self) -> &[[u16; 4]] {
        &self.primitive().joints
    }
    fn skin_weights(&self) -> &[[f32; 4]] {
        &self.primitive().weights
    }
    fn anchors(&self) -> &[u32] {
        &self.primitive().anchors
    }
    fn morph_count(&self) -> usize {
        self.primitive().morphs.len()
    }
    fn morph(&self, index: usize) -> Option<axcenity_render::MorphView<'_>> {
        let primitive = self.primitive();
        let morph = primitive.morphs.get(index)?;
        let drawn = self.drawn_normals.get_or_init(|| {
            let scale = self.model.normal_scale();
            primitive
                .morphs
                .iter()
                .map(|morph| axcenity_assets::drawn_morph_normals(morph, &primitive.normals, scale))
                .collect()
        });
        Some(axcenity_render::MorphView {
            target: morph.target,
            corners: &morph.corners,
            positions: &morph.positions,
            normals: &drawn[index],
        })
    }
    fn lod_count(&self) -> usize {
        self.copies.len()
    }
    fn lod(&self, level: usize) -> Option<&Arc<dyn MeshSource>> {
        let copy = self.copies.get(level.checked_sub(1)?)?;
        Some(copy.get_or_init(|| {
            Arc::new(ModelMesh {
                model: self.model.clone(),
                index: self.index,
                stand_in_primitive: self.stand_in_primitive,
                level,
                copies: Vec::new(),
                stand_in: (StandInOf::Own, OnceLock::new()),
                drawn_normals: OnceLock::new(),
            })
        }))
    }
    fn stand_in(&self) -> StandIn<'_> {
        let mesh = |index: usize| {
            self.stand_in.1.get_or_init(|| {
                Arc::new(ModelMesh {
                    model: self.model.clone(),
                    index,
                    stand_in_primitive: true,
                    level: 0,
                    copies: Vec::new(),
                    stand_in: (StandInOf::Own, OnceLock::new()),
                    drawn_normals: OnceLock::new(),
                })
            })
        };
        match self.stand_in.0 {
            StandInOf::Own => StandIn::Own,
            StandInOf::Covered(index) => StandIn::Covered(mesh(index)),
            StandInOf::Proxy(index) => StandIn::Mesh(mesh(index)),
        }
    }
    fn clusters(&self) -> Option<&Arc<axcenity_render::clusters::ClusterMesh>> {
        // Only the full mesh: its clusters index its own corners.
        // (A hairstyle with strands has none: its level 0 is its strands.)
        match self.level {
            0 if !self.stand_in_primitive && self.full().strands.is_empty() => {
                self.full().clusters.as_ref()
            }
            _ => None,
        }
    }
}

/// How much to stretch the 1×1×1 mesh. Balls stay round and cylinders stay
/// circular, whatever their `Size`: they use the smallest size that fits.
fn mesh_scale(shape: PartType, size: Vec3) -> Vec3 {
    match shape {
        PartType::Block | PartType::Wedge | PartType::CornerWedge => size,
        PartType::Ball => Vec3::splat(size.min_element()),
        PartType::Cylinder | PartType::Capsule => {
            let diameter = size.y.min(size.z);
            Vec3::new(size.x, diameter, diameter)
        }
    }
}

#[cfg(test)]
mod tests;
