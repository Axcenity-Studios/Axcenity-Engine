//! Which properties go in which section of the panel, in panel order, and
//! which are rare settings shown under Advanced.

use super::*;
use axcenity_locale::tr_key;

/// One group of properties in the panel, such as "Appearance".
#[derive(Debug, PartialEq)]
pub struct Section {
    pub title: &'static str,
    pub properties: Vec<(&'static str, Value)>,
}

/// The groups, in panel order, and which properties go in each. Name and
/// ClassName come first, under "Data", and aren't in the property map.
pub(super) const GROUPS: [(&str, &[&str]); 59] = [
    (
        tr_key("Appearance"),
        &[
            "Color",
            "Material",
            "MaterialVariant",
            "BlueprintTexture",
            "Metalness",
            "Roughness",
            "Transparency",
            "EmissiveColor",
            "Emission",
            "CastShadow",
            "WeatherSurface",
            "TerrainBlend",
            "DetailScale",
        ],
    ),
    (
        tr_key("Behavior"),
        &[
            "Locked",
            "Anchored",
            "CanCollide",
            "CanTouch",
            "CanQuery",
            "CollisionGroup",
            "WindAffected",
        ],
    ),
    (
        tr_key("Physics"),
        &[
            "CustomPhysicalProperties",
            "Massless",
            "LinearDrag",
            "AngularDrag",
            "RollingFriction",
            "AssemblyLinearVelocity",
            "AssemblyAngularVelocity",
            "Gravity",
            "PhysicsInterpolation",
        ],
    ),
    (tr_key("Wind"), &["GlobalWind"]),
    // The Workspace's cap on `SpawnDecal`'s decals (Phase 75).
    (tr_key("Decals"), &["MaxSpawnedDecals"]),
    // The Workspace's world streaming (Phase 80).
    (
        tr_key("Streaming"),
        &[
            "StreamingEnabled",
            "StreamingMinRadius",
            "StreamingTargetRadius",
            "ModelStreamingMode",
        ],
    ),
    // A Decal's or ProjectedDecal's picture, and a ProjectedDecal's box.
    // Its Color is under Appearance, with its Transparency.
    (
        tr_key("Decal"),
        &[
            "Texture",
            "Face",
            "UnitsPerTileU",
            "UnitsPerTileV",
            "FadeAngle",
            "IgnoreCharacters",
            "OnlyOnSnow",
        ],
    ),
    // A ProjectedDecal's maps: grooves, shine and depth (cracks, oil,
    // gravel).
    (
        tr_key("Decal Surface"),
        &[
            "NormalMap",
            "RoughnessMap",
            "HeightMap",
            "Roughness",
            "NormalStrength",
            "Depth",
        ],
    ),
    (tr_key("Box"), &["Position", "Orientation", "Size"]),
    (
        tr_key("Part"),
        &["Shape", "MeshId", "Position", "Orientation", "Size"],
    ),
    (tr_key("Pivot"), &["PivotOffset"]),
    (tr_key("Terrain"), &["Position", "Size", "DataFolder"]),
    (
        tr_key("Surface"),
        &[
            "MaterialName",
            "ColorMap",
            "NormalMap",
            "MetalnessMap",
            "RoughnessMap",
            "EmissiveMap",
            "AmbientOcclusionMap",
            "OpacityMap",
            "SpecularMap",
            "HeightMap",
            "DetailMap",
        ],
    ),
    (
        tr_key("Map Settings"),
        &[
            "NormalStrength",
            "NormalMapDirectX",
            "MetalnessChannel",
            "RoughnessChannel",
            "InvertRoughness",
            "AmbientOcclusionChannel",
            "AmbientOcclusionStrength",
            "OpacityChannel",
            "InvertOpacity",
            "EmissiveStrength",
            "ClearCoat",
            "ClearCoatRoughness",
            "DetailTiling",
            "DetailStrength",
        ],
    ),
    (
        tr_key("Tiling"),
        &[
            "TileSize",
            "Tiling",
            "Offset",
            "TextureRotation",
            "TextureOffset",
            "Triplanar",
            "AntiTiling",
            "MacroVariation",
            "HeightBlend",
            "ParallaxDepth",
        ],
    ),
    (
        tr_key("Auto Material"),
        &[
            "AutoEnabled",
            "MinHeight",
            "MaxHeight",
            "HeightFade",
            "MinSlope",
            "MaxSlope",
            "SlopeFade",
            "RuleStrength",
            "RuleNoise",
            "NoiseScale",
        ],
    ),
    (
        tr_key("UI"),
        &[
            "Class",
            "Id",
            "Theme",
            "Enabled",
            "Visible",
            "Interactable",
            "Tooltip",
            "Selectable",
            "NextSelectionUp",
            "NextSelectionDown",
            "NextSelectionLeft",
            "NextSelectionRight",
            "AccessibleName",
            "HoverSound",
            "ClickSound",
            "Position",
            "Size",
            "Rotation",
            "BackgroundColor",
            "BackgroundTransparency",
            "Text",
            "TextKey",
            "Placeholder",
            "TextColor",
            "TextTransparency",
            "TextSize",
            "TextScaled",
            "RichText",
            "MultiLine",
            "Image",
            "ImageTransparency",
            "CurrentPage",
            "Columns",
            "UnitsOffset",
            "MaxDistance",
            "ScaleMode",
            "ScreenInsets",
            "DesignWidth",
            "DesignHeight",
            "ZIndex",
            "DisplayOrder",
            "CanvasSize",
            "CanvasPosition",
            "ScrollingDirection",
            "ScrollBarThickness",
            "AutomaticCanvasSize",
        ],
    ),
    (
        tr_key("Audio"),
        &[
            "SoundId",
            "Playing",
            "Volume",
            "Looped",
            "PlaybackSpeed",
            "Spatial",
            "Outdoors",
            "Position",
            "RollOffMinDistance",
            "RollOffMaxDistance",
            "RollOffMode",
            "TimePosition",
            "TimeLength",
            "SoundGroup",
        ],
    ),
    (
        tr_key("Animation"),
        &[
            "StateMachine",
            "Clip",
            "AutoPlay",
            "Enabled",
            "Speed",
            "Looped",
        ],
    ),
    // AutoPlay is also the Animation group's: a Sequence needs its own.
    (
        tr_key("Sequence"),
        &["SequenceId", "AutoPlay", "Skippable", "LockPlayerInput"],
    ),
    (
        tr_key("Time of Day"),
        &[
            "SunMode",
            "ClockTime",
            "Date",
            "GeographicLatitude",
            "GeographicLongitude",
            "TimeZone",
            "NorthOffset",
            "LightUnits",
            "SunIlluminance",
        ],
    ),
    (
        tr_key("Shadows"),
        &[
            "ShadowsEnabled",
            "ShadowDistance",
            "ShadowSoftness",
            "AmbientOcclusionIntensity",
        ],
    ),
    (
        tr_key("Sky"),
        &[
            "SkyTopColor",
            "SkyHorizonColor",
            "GroundColor",
            "EnvironmentIntensity",
            "SkyOcclusion",
            "SkyImage",
        ],
    ),
    (tr_key("Fog"), &["FogColor", "FogStart", "FogEnd"]),
    // An Atmosphere's air (a preset in its header; the tints and the
    // viewer's height under Advanced), then its height fog.
    (
        tr_key("Atmosphere"),
        &[
            "Density",
            "Haze",
            "Glare",
            "AerialPerspective",
            "Offset",
            "Color",
            "Decay",
            "NightGlow",
        ],
    ),
    (
        tr_key("Height Fog"),
        &["FogDensity", "FogHeight", "FogFalloff", "FogStart"],
    ),
    (
        tr_key("Clouds"),
        &["Cover", "Density", "Speed", "Direction"],
    ),
    // A Weather: what falls and how wet it is, then the snow on the
    // ground (the fine-tuning of each under Advanced).
    (
        tr_key("Weather"),
        &[
            "Enabled",
            "Precipitation",
            "Intensity",
            "Wetness",
            "Lightning",
            "TransitionTime",
            "OcclusionEnabled",
            "SurfaceMask",
        ],
    ),
    (
        tr_key("Snow"),
        &[
            "SnowCover",
            "SnowThickness",
            "FootprintsEnabled",
            "FootprintFadeTime",
            "SnowSlowdown",
            "OpenSnowShare",
            "CanopySnowShare",
            "Icicles",
        ],
    ),
    // A Weathering: how old, then how much of each it can come to.
    (
        tr_key("Weathering"),
        &[
            "Enabled",
            "Age",
            "Grime",
            "Damp",
            "Rust",
            "Moss",
            "PeelingPaint",
            "DampHeight",
            "FollowsClimate",
            "Seed",
        ],
    ),
    // A Season: the time of year and what drives it, then the plants'
    // look it sets (set by hand only while it doesn't follow the
    // calendar).
    (
        tr_key("Season"),
        &[
            "Season",
            "Progress",
            "Strength",
            "FollowsCalendar",
            "FollowsWeather",
        ],
    ),
    (
        tr_key("Foliage"),
        &[
            "LeafColor",
            "LeafFall",
            "Dryness",
            "Freshness",
            "LeafLitter",
            "FallingLeaves",
            "LitterFreshness",
        ],
    ),
    // A Climate (Paul 2026-12-24: one alphabetical wall of 38 rows): its
    // year and clock, what it sets, its temperature, snow, leaves, and
    // what it reads now.
    (
        tr_key("Climate"),
        &[
            "Enabled",
            "Biome",
            "Day",
            "ClockRunning",
            "DayLength",
            "LengthUnit",
            "Seed",
        ],
    ),
    (
        tr_key("Drives"),
        &["DrivesClock", "DrivesClouds", "DrivesWind", "DrivesLeaves"],
    ),
    (
        tr_key("Temperature"),
        &[
            "RainSnowTemperature",
            "FrontStrength",
            "FrontDays",
            "TransitionDays",
            "SleetBand",
            "LapseRate",
        ],
    ),
    (
        tr_key("Snow and Melt"),
        &[
            "MaxSnowDepth",
            "SnowfallRate",
            "MeltRate",
            "StormVariance",
            "SunMelt",
            "CanopyMelt",
            "DryingRate",
        ],
    ),
    (
        tr_key("Leaves"),
        &[
            "LeafTurnTemperature",
            "BudBurstWarmth",
            "LeafTurnRate",
            "LeafFallRate",
            "LitterDecay",
        ],
    ),
    (
        tr_key("Now"),
        &[
            "Temperature",
            "CurrentSeason",
            "SeasonProgress",
            "Storming",
            "SnowDepth",
            "CanopySnowDepth",
            "LeafColor",
            "LeafFall",
            "LeafLitter",
        ],
    ),
    // A ClimateSeason: how long, how warm and how stormy.
    (
        tr_key("Season Weather"),
        &[
            "Season",
            "Length",
            "MinTemperature",
            "MaxTemperature",
            "PrecipitationChance",
            "StormMinHours",
            "StormMaxHours",
            "DrySpellMinHours",
            "DrySpellMaxHours",
            "IntensityMin",
            "IntensityMax",
        ],
    ),
    // The SoundService: the world's acoustics, footsteps and weather
    // sounds (Paul 2026-12-24: one flat Other list).
    (tr_key("Acoustics"), &["AutoReverb", "Occlusion"]),
    (tr_key("Footsteps"), &["Footsteps", "FootstepVolume"]),
    (
        tr_key("Weather Sounds"),
        &[
            "WeatherSounds",
            "WeatherVolume",
            "RainVolume",
            "SnowVolume",
            "ThunderVolume",
            "WindVolume",
        ],
    ),
    // A LightProbeVolume's or ReflectionProbe's bake and spacing.
    (tr_key("Probe"), &["Bake", "Spacing", "BlendDistance"]),
    (
        tr_key("Gear"),
        &["Enabled", "Joint0", "Joint1", "Ratio", "Direction"],
    ),
    (tr_key("Outlines"), &["Enabled", "Thickness"]),
    (
        tr_key("Color Correction"),
        &[
            "Enabled",
            "Brightness",
            "Contrast",
            "Saturation",
            "TintColor",
            "ShadowTint",
            "HighlightTint",
            "Balance",
            "Curve",
            "CurvePivot",
            "LookupTable",
            "Posterize",
            "Palette",
        ],
    ),
    (
        tr_key("Lens"),
        &[
            "Enabled",
            "AutoFocus",
            "FocusDistance",
            "InFocusRadius",
            "NearIntensity",
            "FarIntensity",
            "ApertureBlades",
            "BladeRotation",
            "Intensity",
            "CameraBlur",
            "Size",
            "Spread",
            "Dirt",
            "Color",
        ],
    ),
    (
        tr_key("Water"),
        &[
            "Enabled",
            "Water",
            "WaterLevel",
            "FluidDensity",
            "FluidDrag",
            "FluidAngularDrag",
            "WaterCurrent",
            "Buoyancy",
            "Swimmable",
            "WavePhysics",
            "WaterColor",
            "WaterClarity",
            "WaveHeight",
            "WaveLength",
            "WaveSpeed",
            "WaveDirection",
            "WaveVariation",
            "SwellHeight",
            "SwellLength",
            "SwellDirection",
            "Priority",
        ],
    ),
    (
        tr_key("Graphics Volume"),
        &["Enabled", "BlendDistance", "Priority"],
    ),
    (
        tr_key("Weather Volume"),
        &[
            "Enabled",
            "Precipitation",
            "Snow",
            "Wetness",
            "BlendDistance",
            "Priority",
        ],
    ),
    (
        tr_key("Effect"),
        &[
            "Enabled",
            "Exposure",
            "Start",
            "End",
            "Intensity",
            "Threshold",
        ],
    ),
    // Lighting's exposure, the inspector overhaul's reference section
    // (Paul 2026-12-24): a preset in its header, Auto Exposure, then what
    // it changes (Compensation and the EV range, one row with MaxExposure),
    // or the fixed Exposure while it's off; the fine-tuning under Advanced.
    (
        tr_key("Exposure"),
        &[
            "AutoExposure",
            "Exposure",
            "ExposureCompensation",
            "MinExposure",
            "MaxExposure",
            "ExposureAdaptationSpeed",
            "ExposureBrightenSpeed",
            "ExposureDarkKeep",
            "LocalExposure",
        ],
    ),
    (
        tr_key("Tone & Bloom"),
        &[
            "PostProcessingEnabled",
            "ToneMapping",
            "BloomEnabled",
            "BloomIntensity",
            "BloomThreshold",
        ],
    ),
    (
        tr_key("Light"),
        &[
            "Enabled",
            "Color",
            "Brightness",
            "Lumens",
            "Range",
            "Angle",
            "Width",
            "Height",
            "Direction",
            "Shadows",
            "ShadowStart",
            "SourceRadius",
            "Locked",
        ],
    ),
    // Where a light or emitter stands when it isn't in a part.
    (tr_key("Placement"), &["Position", "Orientation"]),
    (
        tr_key("Emitter"),
        &[
            "Locked",
            "Enabled",
            "ParticleType",
            "Texture",
            "Rate",
            "Bursts",
            "Duration",
            "Lifetime",
            "Speed",
            "SpeedOverLife",
            "VelocityInheritance",
            "Direction",
            "SpreadAngle",
            "Shape",
            "ShapeStyle",
            "ShapeInOut",
            "Acceleration",
            "Drag",
            "WindAffectsDrag",
            "Collides",
            "Bounce",
            "LifetimeLoss",
            "EmitOn",
            "EmitCount",
        ],
    ),
    (
        tr_key("Particles"),
        &[
            "Size",
            "SizeEnd",
            "Color",
            "ColorEnd",
            "Transparency",
            "TransparencyEnd",
            "SizeOverLife",
            "ColorOverLife",
            "TransparencyOverLife",
            "Rotation",
            "RotSpeed",
            "FlipbookLayout",
            "FlipbookMode",
            "FlipbookFramerate",
            "FlipbookStartRandom",
            "LightEmission",
            "LightInfluence",
            "Brightness",
        ],
    ),
    // A VehicleSeat's: how its car drives, then what it's told and shows.
    // Only a VehicleSeat's panel shows it: Torque and Speed are other
    // classes' too.
    (
        tr_key("Driving"),
        &[
            "VehiclePreset",
            "MaxSpeed",
            "Torque",
            "Gears",
            "IdleRpm",
            "RedlineRpm",
            "BrakeStrength",
            "SteerAngle",
            "TurnSpeed",
            "Ackermann",
            "SteerAtSpeed",
            "AntiRoll",
            "BodyRoll",
            "Throttle",
            "Steer",
            "HandBrake",
            "Speed",
            "Gear",
            "Rpm",
        ],
    ),
    (
        tr_key("Movement"),
        &[
            "MovementPreset",
            "Movement",
            "WalkSpeed",
            "RunSpeed",
            "JumpHeight",
            "Jump",
            "MaxSlopeAngle",
            "MaxStepHeight",
            "Crouch",
            "CrouchHeight",
            "CrouchSpeedScale",
            "SnowSpeedScale",
            "SwimSpeed",
            "SwimVerticalSpeed",
            "SwimDepth",
            "PushForce",
            "Acceleration",
            "Deceleration",
            "AirControl",
            "CoyoteTime",
            "JumpBuffer",
            "MaxJumps",
            "JumpCutoff",
            "TerminalVelocity",
            "GroundFriction",
            "CollisionMode",
            "ClimbSpeed",
            "WallClimb",
            "MantleHeight",
            "LedgeGrab",
            "WallJump",
            "SlopeSlide",
            "TurnSpeed",
            "CameraDistance",
            "CameraMinZoomDistance",
            "CameraMaxZoomDistance",
            "CameraHeight",
            "EyeHeight",
        ],
    ),
];

/// True for a property that names a texture file, such as `ColorMap`.
pub fn is_map(name: &str) -> bool {
    (name.ends_with("Map") && name != "NormalMapDirectX") || name == "Texture"
}
/// Where properties that no group lists go, so a new property always shows.
pub(super) const OTHER: &str = "Other";

/// `instance`'s properties grouped into sections, in panel order. Empty
/// sections are left out.
pub fn sections(instance: &Instance) -> Vec<Section> {
    if let Some(layout) = super::labels::layout(instance.class()) {
        return laid_out(instance, layout);
    }
    let mut sections: Vec<Section> = GROUPS
        .iter()
        .filter(|(title, _)| match *title {
            "Part" => instance.class().is_base_part(),
            "Surface" | "Map Settings" => matches!(
                instance.class(),
                ClassName::SurfaceAppearance | ClassName::TerrainLayer
            ),
            "Terrain" => instance.class() == ClassName::Terrain,
            "Decal" => matches!(
                instance.class(),
                ClassName::Decal | ClassName::ProjectedDecal
            ),
            "Box" | "Decal Surface" => instance.class() == ClassName::ProjectedDecal,
            "Tiling" => {
                instance.class().is_base_part()
                    || matches!(
                        instance.class(),
                        ClassName::TerrainLayer | ClassName::SurfaceAppearance
                    )
            }
            "Auto Material" => instance.class() == ClassName::TerrainLayer,
            "UI" => crate::style_panel::is_styled(instance.class()),
            "Audio" => instance.class() == ClassName::Sound,
            "Time of Day" | "Shadows" | "Sky" | "Fog" | "Exposure" | "Tone & Bloom" => {
                instance.class() == ClassName::Lighting
            }
            "Atmosphere" | "Height Fog" => instance.class() == ClassName::Atmosphere,
            "Clouds" => instance.class() == ClassName::Clouds,
            "Weather" | "Snow" => instance.class() == ClassName::Weather,
            "Outlines" => instance.class() == ClassName::OutlineEffect,
            "Acoustics" | "Footsteps" | "Weather Sounds" => {
                instance.class() == ClassName::SoundService
            }
            "Probe" => matches!(
                instance.class(),
                ClassName::LightProbeVolume | ClassName::ReflectionProbe
            ),
            "Gear" => instance.class() == ClassName::GearConstraint,
            "Weathering" => instance.class() == ClassName::Weathering,
            "Season" | "Foliage" => instance.class() == ClassName::Season,
            "Climate" | "Drives" | "Temperature" | "Snow and Melt" | "Leaves" | "Now" => {
                instance.class() == ClassName::Climate
            }
            "Season Weather" => instance.class() == ClassName::ClimateSeason,
            "Color Correction" => instance.class() == ClassName::ColorCorrectionEffect,
            "Lens" => instance.class().is_lens_effect(),
            "Graphics Volume" => instance.class() == ClassName::GraphicsVolume,
            "Weather Volume" => instance.class() == ClassName::WeatherVolume,
            "Water" => matches!(
                instance.class(),
                ClassName::WaterVolume | ClassName::Terrain
            ),
            "Effect" => matches!(
                instance.class(),
                ClassName::ExposureEffect | ClassName::FogEffect | ClassName::BloomEffect
            ),
            "Light" => instance.class().is_light(),
            "Placement" => instance.class().can_stand_free(),
            "Emitter" | "Particles" => instance.class() == ClassName::ParticleEmitter,
            "Animation" => matches!(instance.class(), ClassName::Animator | ClassName::Animation),
            "Sequence" => instance.class() == ClassName::Sequence,
            "Movement" => instance.class().is_character_controller(),
            "Driving" => instance.class() == ClassName::VehicleSeat,
            // A lens effect's Color is in its own section.
            // An Atmosphere's Color is in its own section.
            "Appearance" | "Behavior" => {
                instance.class() != ClassName::ParticleEmitter
                    && !instance.class().is_lens_effect()
                    && instance.class() != ClassName::Atmosphere
                    && !instance.class().is_light()
            }
            _ => true,
        })
        .map(|&(title, names)| Section {
            title,
            properties: names
                .iter()
                .filter_map(|&name| Some((name, instance.property(name)?.clone())))
                .collect(),
        })
        .collect();
    // Everything no shown section holds: a property named only in other
    // classes' groups (a gear's Enabled, a probe's BlendDistance) used to
    // be hidden altogether.
    let other = instance
        .properties()
        .filter(|(name, _)| {
            !sections
                .iter()
                .any(|section| section.properties.iter().any(|(shown, _)| shown == name))
        })
        .map(|(name, value)| (name, value.clone()))
        .collect();
    sections.push(Section {
        title: OTHER,
        properties: other,
    });
    sections.retain(|section| !section.properties.is_empty());
    sections
}

/// The sections of a class with a layout of its own (`labels.rs`): its
/// sections, then its rare settings (which the panel moves under
/// Advanced), then anything the layout doesn't name, under Other, so a new
/// property always shows.
fn laid_out(instance: &Instance, layout: &super::labels::Layout) -> Vec<Section> {
    let take = |rows: &[(&'static str, &'static str)]| -> Vec<(&'static str, Value)> {
        rows.iter()
            .filter_map(|&(name, _)| Some((name, instance.property(name)?.clone())))
            .collect()
    };
    let mut sections: Vec<Section> = layout
        .sections
        .iter()
        .map(|&(title, rows)| Section {
            title,
            properties: take(rows),
        })
        .collect();
    sections.push(Section {
        title: ADVANCED,
        properties: take(layout.advanced),
    });
    let named = |name: &str| {
        layout
            .sections
            .iter()
            .flat_map(|(_, rows)| rows.iter())
            .chain(layout.advanced)
            .any(|(code, _)| *code == name)
    };
    sections.push(Section {
        title: OTHER,
        properties: instance
            .properties()
            .filter(|(name, _)| !named(name))
            .map(|(name, value)| (name, value.clone()))
            .collect(),
    });
    sections.retain(|section| !section.properties.is_empty());
    sections
}

/// The title of the section that holds rare settings.
pub(super) const ADVANCED: &str = tr_key("Advanced");

/// Whether `name` on a `class` is a rare setting, shown in the Advanced
/// section instead of its group (the list Paul approved, 2026-11-10).
pub fn is_advanced(class: ClassName, name: &str) -> bool {
    if let Some(rare) = super::labels::is_rare(class, name) {
        return rare;
    }
    let names: &[&str] = if class.is_base_part() {
        &[
            "MaterialVariant",
            "BlueprintTexture",
            "EmissiveColor",
            "Emission",
            "CanQuery",
            "CollisionGroup",
            "WindAffected",
            "CustomPhysicalProperties",
            "Massless",
            "LinearDrag",
            "AngularDrag",
            "RollingFriction",
            "AssemblyLinearVelocity",
            "AssemblyAngularVelocity",
            "TileSize",
        ]
    } else if crate::style_panel::is_styled(class) {
        &[
            "Class",
            "Id",
            "Interactable",
            "Selectable",
            "NextSelectionUp",
            "NextSelectionDown",
            "NextSelectionLeft",
            "NextSelectionRight",
            "AccessibleName",
            "TextKey",
            "RichText",
        ]
    } else if class.is_character_controller() {
        &[
            "MaxSlopeAngle",
            "MaxStepHeight",
            "CrouchHeight",
            "CrouchSpeedScale",
            "SnowSpeedScale",
            "SwimVerticalSpeed",
            "SwimDepth",
            "CameraMinZoomDistance",
            "CameraMaxZoomDistance",
            "FootPlacement",
            "MoveDirection",
            "PlatformStand",
            "Sit",
            "TurnSpeed",
        ]
    } else {
        match class {
            ClassName::ParticleEmitter => &[
                "Drag",
                "WindAffectsDrag",
                "LightEmission",
                "LightInfluence",
                "Brightness",
            ],
            // How it fades, where it's at and what it plays through.
            ClassName::Sound => &["RollOffMode", "TimePosition", "TimeLength", "SoundGroup"],
            ClassName::Model => &[],
            // The sky's tints and the viewer's height, and how the height
            // fog thins and where it starts.
            ClassName::Atmosphere => &[
                "Offset",
                "Color",
                "Decay",
                "NightGlow",
                "FogFalloff",
                "FogStart",
            ],
            ClassName::Weather => &[
                "TransitionTime",
                "OcclusionEnabled",
                "SurfaceMask",
                "FootprintFadeTime",
                "SnowSlowdown",
                "OpenSnowShare",
                "CanopySnowShare",
                "Icicles",
            ],
            // Split toning, the curve and the stylised looks.
            ClassName::ColorCorrectionEffect => &[
                "ShadowTint",
                "HighlightTint",
                "Balance",
                "Curve",
                "CurvePivot",
                "Posterize",
                "Palette",
            ],
            ClassName::DepthOfFieldEffect => &["ApertureBlades", "BladeRotation"],
            ClassName::Weathering => &["DampHeight", "FollowsClimate", "Seed"],
            ClassName::Season => &["FollowsWeather", "LitterFreshness"],
            // A Climate's tuning: what most never change.
            ClassName::Climate => &[
                "LengthUnit",
                "Seed",
                "TransitionDays",
                "SleetBand",
                "LapseRate",
                "StormVariance",
                "SunMelt",
                "CanopyMelt",
                "DryingRate",
                "LeafTurnRate",
                "LeafFallRate",
                "LitterDecay",
                "SnowDepth",
                "CanopySnowDepth",
                "LeafColor",
                "LeafFall",
                "LeafLitter",
            ],
            ClassName::ClimateSeason => &["DrySpellMinHours", "IntensityMin"],
            // A light's shadow fine-tuning, and its lock.
            class if class.is_light() => &["ShadowStart", "SourceRadius", "Locked"],
            // Automatic exposure's fine-tuning, under Exposure's own
            // Advanced fold (the inspector overhaul's reference section).
            ClassName::Lighting => &[
                "ExposureAdaptationSpeed",
                "ExposureBrightenSpeed",
                "ExposureDarkKeep",
                "LocalExposure",
            ],
            _ => &[],
        }
    };
    names.contains(&name)
}

/// The curve that replaces a ParticleEmitter's start and end pair while it is
/// set, so Properties can grey the pair out: `Size` and `SizeEnd` give
/// `SizeOverLife`, and so on.
pub(super) fn replacing_curve(name: &str) -> Option<&'static str> {
    match name {
        "Size" | "SizeEnd" => Some("SizeOverLife"),
        "Color" | "ColorEnd" => Some("ColorOverLife"),
        "Transparency" | "TransparencyEnd" => Some("TransparencyOverLife"),
        _ => None,
    }
}

/// Whether `name` is left out while another setting of `instance` is off,
/// because it does nothing then (inspector overhaul): automatic exposure's
/// settings while Auto Exposure is off, the fixed Exposure while it's on,
/// bloom's while bloom is off, and tone mapping and bloom while
/// post-processing is off. A range row's second end (MaxExposure, drawn on
/// MinExposure's row) is always left out.
pub fn hidden_by(world: &World, instance: &Instance, name: &str) -> bool {
    let off = |parent: &str| instance.property(parent) == Some(&Value::Bool(false));
    match (instance.class(), name) {
        // A range row's high end is drawn on its low end's row.
        (class, name) if super::values::is_range_high(class, name) => true,
        // Simple sun mode is an equinox day at the latitude: the date, the
        // place's longitude, its time zone and north do nothing.
        (ClassName::Lighting, "Date" | "TimeZone" | "GeographicLongitude" | "NorthOffset") => {
            instance
                .property("SunMode")
                .is_some_and(|mode| matches!(mode, Value::EnumItem(item) if item.item == "Simple"))
        }
        (
            ClassName::Lighting,
            "ExposureCompensation"
            | "MinExposure"
            | "ExposureAdaptationSpeed"
            | "ExposureBrightenSpeed"
            | "ExposureDarkKeep"
            | "LocalExposure",
        ) => off("AutoExposure"),
        (ClassName::Lighting, "Exposure") => !off("AutoExposure"),
        // The sun's lux only count in physical light units.
        (ClassName::Lighting, "SunIlluminance") => instance
            .property("LightUnits")
            .is_some_and(|units| matches!(units, Value::EnumItem(item) if item.item == "Artistic")),
        (ClassName::Lighting, "ShadowDistance" | "ShadowSoftness") => off("ShadowsEnabled"),
        // Nothing falling: no how hard, no lightning.
        (ClassName::Weather, "Intensity" | "Lightning") => instance
            .property("Precipitation")
            .is_some_and(|what| matches!(what, Value::EnumItem(item) if item.item == "None")),
        (ClassName::Weather, "FootprintFadeTime") => off("FootprintsEnabled"),
        // Focused by itself: its focus distance is found, not set.
        (ClassName::DepthOfFieldEffect, "FocusDistance") => !off("AutoFocus"),
        // Set by hand only while the Season doesn't follow the calendar.
        (ClassName::Season, "LeafColor" | "LeafFall" | "Dryness" | "Freshness") => {
            !off("FollowsCalendar")
        }
        // A stopped clock has no day length; leaves it doesn't drive keep
        // their Season's own.
        (ClassName::Climate, "DayLength") => off("ClockRunning"),
        (
            ClassName::Climate,
            "LeafTurnTemperature"
            | "BudBurstWarmth"
            | "LeafTurnRate"
            | "LeafFallRate"
            | "LitterDecay",
        ) => off("DrivesLeaves"),
        (ClassName::OutlineEffect, "Thickness") => off("Enabled"),
        // The SoundService's volumes, while what they're for is on.
        (ClassName::SoundService, "FootstepVolume") => off("Footsteps"),
        (
            ClassName::SoundService,
            "WeatherVolume" | "RainVolume" | "SnowVolume" | "ThunderVolume" | "WindVolume",
        ) => off("WeatherSounds"),
        (ClassName::Workspace, "StreamingMinRadius") => off("StreamingEnabled"),
        // A lamp's strength is its Brightness in artistic light units and
        // its Lumens in physical ones (Lighting's Light Units).
        (class, "Brightness" | "Lumens") if class.is_light() => {
            let physical = world.get(world.lighting()).is_some_and(|lighting| {
                axcenity_core::photometry::LightUnits::of_lighting(lighting)
                    == axcenity_core::photometry::LightUnits::Physical
            });
            (name == "Lumens") != physical
        }
        (class, "ShadowStart") if class.is_light() => off("Shadows"),
        // Heard the same everywhere: no place, no fading with distance; an
        // outdoor bed only when it isn't placed.
        (ClassName::Sound, "Position" | "RollOffMinDistance" | "RollOffMode") => off("Spatial"),
        (ClassName::Sound, "Outdoors") => !off("Spatial"),
        (ClassName::Lighting, "ToneMapping" | "BloomEnabled") => off("PostProcessingEnabled"),
        (ClassName::Lighting, "BloomIntensity" | "BloomThreshold") => {
            off("PostProcessingEnabled") || off("BloomEnabled")
        }
        _ => false,
    }
}

/// A plain name for `class`'s `name` where its code name, spaced, wouldn't
/// say what it is (untranslated: draw it with `tr`).
pub fn plain_label(class: ClassName, name: &str) -> Option<&'static str> {
    Some(match (class, name) {
        // One row for both ends of what automatic exposure may do.
        (ClassName::Lighting, "MinExposure") => tr_key("EV Range"),
        (ClassName::Lighting, "Exposure") => tr_key("Fixed Exposure"),
        (ClassName::Lighting, "PostProcessingEnabled") => tr_key("Post-processing"),
        (ClassName::Lighting, "GeographicLatitude") => tr_key("Latitude"),
        (ClassName::Lighting, "GeographicLongitude") => tr_key("Longitude"),
        (ClassName::Lighting, "AmbientOcclusionIntensity") => tr_key("Ambient Occlusion"),
        (ClassName::Lighting, "EnvironmentIntensity") => tr_key("Environment"),
        (ClassName::Lighting, "BloomEnabled") => tr_key("Bloom"),
        (ClassName::Atmosphere, "FogDensity") => tr_key("Density"),
        (ClassName::Atmosphere, "FogHeight") => tr_key("Height"),
        (ClassName::Atmosphere, "FogFalloff") => tr_key("Falloff"),
        (ClassName::Atmosphere, "FogStart") => tr_key("Start"),
        (ClassName::Atmosphere, "Color") => tr_key("Sky Tint"),
        (ClassName::Atmosphere, "Decay") => tr_key("Away From Sun Tint"),
        (ClassName::Atmosphere, "Offset") => tr_key("Viewer Height"),
        (ClassName::Weather, "OcclusionEnabled") => tr_key("Roof Occlusion"),
        (ClassName::Weather, "SnowCover") => tr_key("Cover"),
        (ClassName::Weather, "SnowThickness") => tr_key("Depth"),
        (ClassName::Weather, "FootprintsEnabled") => tr_key("Footprints"),
        (ClassName::Weather, "FootprintFadeTime") => tr_key("Footprint Fade"),
        (ClassName::Weather, "SnowSlowdown") => tr_key("Slows Walkers"),
        (ClassName::Weather, "OpenSnowShare") => tr_key("In the Open"),
        (ClassName::Weather, "CanopySnowShare") => tr_key("Under Trees"),
        (ClassName::ColorCorrectionEffect, "TintColor") => tr_key("Tint"),
        (ClassName::ColorCorrectionEffect, "LookupTable") => tr_key("Look File"),
        (ClassName::DepthOfFieldEffect, "NearIntensity") => tr_key("Near Blur"),
        // A Climate's rows, under their sections' titles.
        (ClassName::Climate, "DrivesClock") => tr_key("Clock"),
        (ClassName::Climate, "DrivesClouds") => tr_key("Clouds"),
        (ClassName::Climate, "DrivesWind") => tr_key("Wind"),
        (ClassName::Climate, "DrivesLeaves") => tr_key("Leaves"),
        (ClassName::Climate, "RainSnowTemperature") => tr_key("Snow Below"),
        (ClassName::Climate, "SleetBand") => tr_key("Sleet Band"),
        (ClassName::Climate, "LapseRate") => tr_key("Colder With Height"),
        (ClassName::Climate, "MaxSnowDepth") => tr_key("Deepest Snow"),
        (ClassName::Climate, "SnowfallRate") => tr_key("Snowfall"),
        (ClassName::Climate, "StormVariance") => tr_key("Storm Variety"),
        (ClassName::Climate, "MeltRate") => tr_key("Melt"),
        (ClassName::Climate, "SunMelt") => tr_key("Sun Melt"),
        (ClassName::Climate, "CanopyMelt") => tr_key("Melt Under Trees"),
        (ClassName::Climate, "DryingRate") => tr_key("Drying"),
        (ClassName::Climate, "LeafTurnTemperature") => tr_key("Turn Below"),
        (ClassName::Climate, "BudBurstWarmth") => tr_key("Bud Burst Warmth"),
        (ClassName::Climate, "LeafTurnRate") => tr_key("Turning"),
        (ClassName::Climate, "LeafFallRate") => tr_key("Falling"),
        (ClassName::Climate, "LitterDecay") => tr_key("Litter Rotting"),
        (ClassName::Climate, "CurrentSeason") => tr_key("Season"),
        (ClassName::Climate, "SeasonProgress") => tr_key("Season Progress"),
        (ClassName::Climate, "CanopySnowDepth") => tr_key("Snow Under Trees"),
        (ClassName::ClimateSeason, "MinTemperature") => tr_key("Temperature"),
        (ClassName::ClimateSeason, "PrecipitationChance") => tr_key("Storm Chance"),
        (ClassName::ClimateSeason, "StormMinHours") => tr_key("Storm Length"),
        (ClassName::ClimateSeason, "DrySpellMinHours") => tr_key("Dry Spell"),
        (ClassName::ClimateSeason, "IntensityMin") => tr_key("Storm Strength"),
        (ClassName::Weathering, "PeelingPaint") => tr_key("Peeling Paint"),
        (ClassName::Workspace, "MaxSpawnedDecals") => tr_key("Max Decals"),
        (ClassName::Workspace, "StreamingMinRadius") => tr_key("Radius"),
        (ClassName::Model, "ModelStreamingMode") => tr_key("Streaming Mode"),
        (class, "CustomPhysicalProperties") if class.is_base_part() => tr_key("Custom Physics"),
        (class, "AssemblyLinearVelocity") if class.is_base_part() => tr_key("Linear Velocity"),
        (class, "AssemblyAngularVelocity") if class.is_base_part() => tr_key("Angular Velocity"),
        (ClassName::SoundService, "Footsteps" | "WeatherSounds") => tr_key("Enabled"),
        (ClassName::SoundService, "FootstepVolume" | "WeatherVolume") => tr_key("Volume"),
        (ClassName::SoundService, "RainVolume") => tr_key("Rain"),
        (ClassName::SoundService, "SnowVolume") => tr_key("Snow"),
        (ClassName::SoundService, "ThunderVolume") => tr_key("Thunder"),
        (ClassName::SoundService, "WindVolume") => tr_key("Wind"),
        (ClassName::Sound, "RollOffMinDistance") => tr_key("Fade Distance"),
        (ClassName::Sound, "RollOffMode") => tr_key("Fade Curve"),
        (ClassName::Sound, "Outdoors") => tr_key("Outdoor Ambience"),
        (ClassName::DepthOfFieldEffect, "FarIntensity") => tr_key("Far Blur"),
        (ClassName::Lighting, "FogStart") | (ClassName::FogEffect, "Start") => tr_key("Distance"),
        _ => return None,
    })
}
