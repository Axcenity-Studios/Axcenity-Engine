//! The bridge between the Instance tree and the renderer, shared by the
//! player and the editor viewport.
//!
//! - [`build_draw_list`] turns the Workspace into a `render::DrawList`.
//! - [`build_draw_list_with_ui`] also lays out on-screen UI for a viewport.
//! - [`FlyCamera`] is the camera both of them look through.
//! - [`Particles`] moves ParticleEmitters' particles and draws them as sprites.
//! - [`TerrainCache`] keeps Terrains' chunk meshes and weights between frames.
//! - [`Blends`] draws moving parts between physics steps.
//! - [`sun_direction`] is where the sun is at a time of day and latitude.
//! - [`asset_files`] lists the models, textures and material files drawing a
//!   world reads.
//! - [`part_material_file`] makes a material file from a Part's look.
//! - [`CameraView`] and [`pick`] find the part under the mouse in the editor.
//! - [`ray_parts`] and [`ray_model`] find where a ray meets a character's
//!   skin as it is drawn (posed, skinned, with its live identity), and
//!   [`corner_drawn`] where a point on it is (Character Studio's handles).
//! - [`rotation_from_orientation`] and back turn a Part's `Orientation` into
//!   a rotation, for drawing and for the editor's rotate tool.

mod aging;
mod blend;
#[cfg(test)]
mod blend_tests;
mod camera;
mod cloths;
mod clouds;
mod color_grading;
mod constraints;
mod decals;
mod draw_list;
mod fog;
mod foliage;
mod garment_cloth;
mod graphics_volumes;
mod ground_bounce;
mod lamp_rooms;
mod room_light;
mod grass;
mod lens;
pub use lens::look_through as look_through_camera;
mod light_probes;
mod material;
#[cfg(test)]
mod material_values_tests;
mod mesh_cache;
mod orientation;
mod outlines;
mod own_head;
mod particles;
mod pick;
mod plant_pick;
mod preload;
#[cfg(test)]
mod reload_tests;
mod retained;
mod rope_links;
mod ropes;
mod skin_tone;
mod streaming;
mod surface_paint;
mod surface_pick;
mod surfaces;
pub use surfaces::{BuiltInMaps, built_in_maps, streamed_files as streamed_surface_files};
mod season;
mod terrain;
mod terrain_water;
mod time_of_day;
#[cfg(test)]
mod unseen_tests;
mod water_ground;
mod water_lod;
mod weather;

pub use blend::Blends;
pub use camera::{FlyCamera, MoveKeys};
pub use draw_list::{
    LightMarker, MarkerKind, Mount, Poses, UiFrame, attach_ui_textures, build_draw_list,
    build_draw_list_posed, build_draw_list_with_ui, build_draw_list_with_ui_interaction,
    instance_box, item_id, item_ids, keeps_its_place, light_markers, mount_of,
};
pub use foliage::brush_color as foliage_brush_color;
pub use foliage::foliage_items;
pub use grass::paint_slot as grass_paint_slot;
pub use light_probes::{LightProbePoints, light_bake_fingerprint, light_probe_points};
pub use material::part_material_file;
pub use orientation::{orientation_from_rotation, rotation_from_orientation};
pub use particles::{
    EffectPreset, GPU_PARTICLE_THRESHOLD, MAX_PER_EMITTER, MAX_SURFACE_RAYS, Particles,
    PresetEmitter, SurfaceHit, Surfaces, built_in as built_in_particle, create_preset,
    preset_emitter,
};
pub use pick::{
    CameraView, Hit, Occluders, Ray, box_edges, part_box_edges, part_half_extent, part_hit,
    parts_in_screen_box, parts_wholly_in_screen_box, pick, pick_hit, pick_hit_skipping,
    pick_hit_where, visible_box_edges,
};
pub use plant_pick::{
    PlantBoxes, PlantHit, PlantRef, PlantSizes, find_plant, ground_in_screen_box, hidden_by_plants,
    pick_plant, plant_box, plants_in_screen_box,
};
pub use preload::{AssetFile, asset_files};
pub use streaming::Streaming;
pub use surface_pick::{
    Corner, MeshHit, PartHit, corner_drawn, corners_drawn, fitted_per_metre, nearest_corner,
    normals_drawn, pick_drawn, pick_surface, placement, ray_model, ray_parts, rest_anchor,
    to_metres, triangle_hit,
};
pub use terrain::{DEFAULT_DETAIL_DISTANCE, TerrainCache, terrain_hit};
pub use time_of_day::sun_direction;
pub use weather::{SurfaceMaskKind, format_surface_mask, paint_surface_mask, parse_surface_mask};
