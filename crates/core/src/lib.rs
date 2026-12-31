//! Axcenity core: the Instance tree that every other crate works with.
//!
//! - [`Arena`] stores values and hands out generational [`Id`]s.
//! - [`World`] is the tree of [`Instance`]s, rooted at `game`.
//! - [`TerrainData`] is a Terrain's heightfield, kept beside its Instance.
//! - [`StringTable`] is the project's UI text in each language, kept by the world.
//! - [`CollisionGroups`] is the project's collision groups, kept by the world.
//! - [`UiSettings`] is the player's game UI settings (text scale, contrast, motion), kept by the world.
//! - [`prefab`] links placed copies to their prefab files and works out their overrides.
//! - [`schema`] describes Instance properties: so far the enums they hold.
//! - [`Value`] is a typed property value, such as a [`Vector3`] or [`Color3`].

pub mod ability;
mod animation;
mod arena;
pub mod breakable;
pub mod formula;
/// Frame-stage timing, in a std-only crate of its own so the renderer can
/// use it without linking `core` (EA01-5); this path still works.
pub use axcenity_bench as bench;
pub mod annotations;
pub mod camera_rig;
mod class;
pub mod climate;
pub mod cloth;
mod collision_groups;
pub mod csg;
pub mod data_layers;
pub mod dialogue;
mod enums;
pub mod face;
pub mod guides;
mod index;
pub mod input;
pub mod items;
mod journal;
pub mod kept_ground;
pub mod locomotion;
mod material_values;
pub mod memory;
pub mod movement_preset;
pub mod optics;
pub mod photometry;
pub mod prefab;
pub mod renames;
pub mod renovation;
mod revisions;
pub mod rope;
pub mod schema;
mod sequence;
pub mod slow_steps;
pub mod sound;
pub mod spline;
pub mod streaming;
mod strings;
pub mod sun;
pub mod surface_paint;
mod terrain;
pub mod tool;
pub mod touch;
mod ui_settings;
pub mod units;
mod value;
pub mod variants;
pub mod vehicle_preset;
pub mod water;
pub mod weather;
pub mod weathering;
mod world;

pub use animation::{
    AnimationTrackState, AnimatorState, LayerWeight, Parameter, PhaseHold, PlayRequest,
    PropertyAnimationState, RagdollHit, RagdollState, Trajectory, TrajectoryIntent,
    TrajectoryPoint,
};
pub use arena::{Arena, Id};
pub use class::{
    ClassName, DEFAULT_ANGULAR_DRAG, DEFAULT_CLOCK_TIME, DEFAULT_LATITUDE, INSTANCE_EVENTS, LAMP_KELVIN,
    TEXTURE_MAP_PROPERTIES,
};
pub use collision_groups::{
    CollisionGroups, DEFAULT_GROUP, MAX_COLLISION_GROUPS, STOPS_CHARACTERS,
};
pub use enums::{
    KeyCode, Material, MaterialPreset, MouseBehavior, PartType, ParticleType, TextureChannel,
    ToneMapping, UserInputState, UserInputType,
};
pub use journal::Edit;
pub use material_values::{
    MATERIAL_COLOUR_AMOUNT, MATERIAL_COLOUR_MAP, MATERIAL_COLOUR_TOWARD, MATERIAL_VALUE_PREFIX,
    material_value_attribute,
};
pub use movement_preset::{may_write, writes_others};
pub use revisions::REVISIONS_KEPT;
pub use sequence::{
    ColorKeypoint, ColorSequence, MAX_KEYPOINTS, NumberKeypoint, NumberSequence, SequenceError,
};
pub use strings::StringTable;
pub use terrain::{
    CHUNK_CELLS, DEFAULT_TERRAIN_HEIGHT, DEFAULT_TERRAIN_SAMPLES, FoliageInstance, FoliagePlant,
    FoliageProp, FoliageSource, GrassWeights, MAX_FOLIAGE_INSTANCES, MAX_GRASS_TYPES,
    MAX_TERRAIN_LAYERS, MAX_TERRAIN_SAMPLES, MIN_TERRAIN_SAMPLES, NO_WATER, PaintWeights,
    RemovedPlant, SampleRect, TerrainData, TerrainError, TerrainRegion, keep_grass_in_range,
    valid_terrain_size,
};
pub use ui_settings::{TEXT_SCALE_RANGE, UI_SETTING_NAMES, UI_SETTING_PREFIX, UiSettings};
pub use value::{
    CFrame, Color3, EnumItem, PhysicalProperties, UDim, UDim2, Value, ValueKind, Vector2, Vector3,
};
pub use world::{
    AttributeError, Change, Descendants, Instance, InstanceId, MASTER_VOLUME_SETTING,
    MAX_ATTRIBUTE_NAME, MOTION_PROPERTIES, PropertyError, RecordedChange, STARTER_CHARACTER,
    TreeError, WORKSPACE_MOVES_KEPT, World, is_attribute_name, tag_is_under,
};
