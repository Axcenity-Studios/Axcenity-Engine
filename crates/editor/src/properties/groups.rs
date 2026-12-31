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
pub(super) const GROUPS: &[(&str, &[&str])] = &[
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
            "DrawDistance",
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
    (
        tr_key("Terrain"),
        &["Position", "Size", "DataFolder", "CastShadow", "CanCollide"],
    ),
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
            "ShoreWetness",
            "SubmergedColor",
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
            "MinWaterDistance",
            "MaxWaterDistance",
            "WaterDistanceFade",
            "RuleStrength",
            "RuleNoise",
            "NoiseScale",
        ],
    ),
    // A UI element: where it sits and what it is, then how it looks, its
    // words, and how it answers the pointer and the gamepad; a container's
    // own settings stay with its layout.
    (
        tr_key("Layout"),
        &[
            "Class",
            "Id",
            "Theme",
            "Enabled",
            "Visible",
            "Interactable",
            "Position",
            "Size",
            "Rotation",
            "ZIndex",
            "DisplayOrder",
            "CurrentPage",
            "Columns",
            "UnitsOffset",
            "MaxDistance",
            "ScreenInsets",
            "DesignWidth",
            "DesignHeight",
            "CanvasSize",
            "CanvasPosition",
            "ScrollingDirection",
            "ScrollBarThickness",
            "AutomaticCanvasSize",
        ],
    ),
    (
        tr_key("Look"),
        &[
            "BackgroundColor",
            "BackgroundTransparency",
            "Image",
            "ImageTransparency",
            "ScaleMode",
        ],
    ),
    (
        tr_key("Text"),
        &[
            "Text",
            "Placeholder",
            "TextColor",
            "TextTransparency",
            "TextSize",
            "TextScaled",
            "MultiLine",
            "TextKey",
            "RichText",
        ],
    ),
    (
        tr_key("Interaction"),
        &[
            "Tooltip",
            "HoverSound",
            "ClickSound",
            "AccessibleName",
            "Selectable",
            "NextSelectionUp",
            "NextSelectionDown",
            "NextSelectionLeft",
            "NextSelectionRight",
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
            "Caption",
            "CaptionKind",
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
            "Moonlight",
            "SunDeclination",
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
            "GroundFromWorld",
            "RoomBounce",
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
    // How the sun's light colors as it sets (presets in its header).
    (tr_key("Sun Color"), &["SunsetWarmth", "SunsetTint"]),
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
            "DaysPerYear",
            "LengthUnit",
            "Seed",
        ],
    ),
    // How real time runs the day and the night, and the seasons' sun.
    (
        tr_key("Day and Night"),
        &[
            "DayLength",
            "DaytimeScale",
            "NightScale",
            "EndlessDay",
            "EndlessNight",
            "SeasonalDaylight",
        ],
    ),
    (
        tr_key("Drives"),
        &[
            "DrivesClock",
            "DrivesWeather",
            "DrivesClouds",
            "DrivesWind",
            "DrivesLeaves",
        ],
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
            "Year",
            "DayOfYear",
            "DayOfSeason",
            "IsDaytime",
            "SunriseTime",
            "SunsetTime",
            "DaylightHours",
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
    // A joint's or weld's parts or attachments, then (hinges, sliders and
    // ball sockets) how far it may go and what drives it, a spring's or
    // rope's own settings, and how the game draws it.
    (
        tr_key("Joint"),
        &[
            "Enabled",
            "Part0",
            "Part1",
            "Attachment0",
            "Attachment1",
            "Length",
            "BreakForce",
            "BreakTorque",
            "CollideBeyond",
        ],
    ),
    (
        tr_key("Limits"),
        &[
            "LimitsEnabled",
            "LowerLimit",
            "UpperLimit",
            "AngularLimitsEnabled",
            "LowerAngle",
            "UpperAngle",
            "TwistLimitsEnabled",
            "TwistLowerAngle",
            "TwistUpperAngle",
            "SwingLimitsEnabled",
            "SwingUpAngle",
            "SwingDownAngle",
            "SwingLeftAngle",
            "SwingRightAngle",
        ],
    ),
    (
        tr_key("Motor"),
        &[
            "ActuatorType",
            "Velocity",
            "MotorMaxForce",
            "TargetPosition",
            "Speed",
            "ServoMaxForce",
            "Stiffness",
            "Damping",
            "Friction",
            "AngularVelocity",
            "MotorMaxTorque",
            "TargetAngle",
            "AngularSpeed",
            "ServoMaxTorque",
            "AngularStiffness",
            "AngularDamping",
            "AngularFriction",
        ],
    ),
    // A cylindrical joint slides and turns, each with a drive of its own.
    (
        tr_key("Slide Motor"),
        &[
            "ActuatorType",
            "Velocity",
            "MotorMaxForce",
            "TargetPosition",
            "Speed",
            "ServoMaxForce",
            "Stiffness",
            "Damping",
            "Friction",
        ],
    ),
    (
        tr_key("Turn Motor"),
        &[
            "AngularActuatorType",
            "AngularVelocity",
            "MotorMaxTorque",
            "TargetAngle",
            "AngularSpeed",
            "ServoMaxTorque",
            "AngularStiffness",
            "AngularDamping",
            "AngularFriction",
        ],
    ),
    // A ball socket's pull toward a pose and its slowing.
    (
        tr_key("Muscle"),
        &["AngularStiffness", "TargetOrientation", "AngularDamping"],
    ),
    (
        tr_key("Spring"),
        &[
            "FreeLength",
            "Stiffness",
            "Damping",
            "MinLength",
            "MaxLength",
        ],
    ),
    (
        tr_key("Winch"),
        &["WinchEnabled", "WinchTarget", "WinchSpeed", "WinchForce"],
    ),
    (
        tr_key("Display"),
        &["Visible", "Color", "Coils", "Radius", "Thickness"],
    ),
    // A spawn point's who and how long its shield lasts.
    (
        tr_key("Spawn"),
        &["Enabled", "Neutral", "TeamColor", "Duration"],
    ),
    (
        tr_key("Health"),
        &[
            "MaxHealth",
            "Health",
            "RegenRate",
            "RegenDelay",
            "Invulnerable",
            "DisplayName",
            "HealthDisplayDistance",
        ],
    ),
    (
        tr_key("Fall Damage"),
        &["FallDamage", "FallDamageThreshold", "FallDamageScale"],
    ),
    (
        tr_key("Prompt"),
        &[
            "Enabled",
            "ActionText",
            "ObjectText",
            "HoldDuration",
            "MaxActivationDistance",
            "RequiresLineOfSight",
            "Dialogue",
            "Action",
            "Exclusivity",
            "PromptStyle",
        ],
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
            "WaterColor",
            // A WaterVolume's tint over its water colour, and how see-through.
            "Color",
            "Transparency",
            "WaterClarity",
            "WaterTurbidity",
            "TurbidityColor",
            "DepthTint",
            "WaterCurrent",
            "Swimmable",
            "Priority",
            // A WaterVolume's part look settings that water doesn't use,
            // folded under this section's Advanced (`WATER_UNUSED`).
            "Material",
            "MaterialVariant",
            "BlueprintTexture",
            "Metalness",
            "Roughness",
            "EmissiveColor",
            "Emission",
            "CastShadow",
            "WeatherSurface",
            "TerrainBlend",
            "DetailScale",
            "DrawDistance",
        ],
    ),
    // A Terrain's or WaterVolume's waves, the long swell under them, and
    // what the water does to what floats in it.
    (
        tr_key("Waves"),
        &[
            "WaveHeight",
            "WaveLength",
            "WaveSpeed",
            "WaveDirection",
            "WaveVariation",
            "Disturbance",
        ],
    ),
    (
        tr_key("Swell"),
        &["SwellHeight", "SwellLength", "SwellDirection"],
    ),
    (
        tr_key("Floating"),
        &[
            "Buoyancy",
            "WavePhysics",
            "FluidDensity",
            "FluidDrag",
            "FluidAngularDrag",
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
            "AutoWhiteBalance",
            "WhiteBalanceStrength",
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
            "Temperature",
            "Brightness",
            "Lumens",
            "Range",
            "Angle",
            "ConeSoftness",
            "Width",
            "Height",
            "Direction",
            "Shadows",
            "ShadowStart",
            "SourceRadius",
            "Locked",
        ],
    ),
    // Where a light or emitter stands when it isn't in a part, or where a
    // light keeps its place on its part (SitsOnPart off).
    (
        tr_key("Placement"),
        &["SitsOnPart", "Position", "Orientation"],
    ),
    (
        tr_key("Emitter"),
        &[
            "Locked",
            "Enabled",
            "ParticleType",
            "Texture",
            "Rate",
            "EmitOn",
            "EmitCount",
            "Lifetime",
            "Speed",
            "Direction",
            "SpreadAngle",
            "Bursts",
            "Duration",
            "SpeedOverLife",
            "VelocityInheritance",
        ],
    ),
    // Where an emitter's particles are born and which way they head.
    (tr_key("Shape"), &["Shape", "ShapeStyle", "ShapeInOut"]),
    (
        tr_key("Particles"),
        &[
            "Size",
            "SizeEnd",
            "Color",
            "ColorEnd",
            "Transparency",
            "TransparencyEnd",
            "Rotation",
            "RotSpeed",
            "SizeOverLife",
            "ColorOverLife",
            "TransparencyOverLife",
        ],
    ),
    (
        tr_key("Forces"),
        &["Acceleration", "Drag", "WindAffectsDrag"],
    ),
    (
        tr_key("Collisions"),
        &["Collides", "Bounce", "LifetimeLoss"],
    ),
    (
        tr_key("Flipbook"),
        &[
            "FlipbookLayout",
            "FlipbookMode",
            "FlipbookFramerate",
            "FlipbookStartRandom",
        ],
    ),
    (
        tr_key("Glow"),
        &["LightEmission", "LightInfluence", "Brightness"],
    ),
    // A VehicleSeat's: how its car drives and steers, then what it's told
    // and shows while driven. Only a VehicleSeat's panel shows them:
    // Torque and Speed are other classes' too.
    (
        tr_key("Driving"),
        &[
            "VehiclePreset",
            "MaxSpeed",
            "Torque",
            "BrakeStrength",
            "Gears",
            "IdleRpm",
            "RedlineRpm",
        ],
    ),
    (
        tr_key("Steering"),
        &[
            "SteerAngle",
            "TurnSpeed",
            "SteerAtSpeed",
            "Ackermann",
            "AntiRoll",
            "BodyRoll",
            "SteeringWheel",
            "SteeringRatio",
        ],
    ),
    (
        tr_key("While Driven"),
        &["Throttle", "Steer", "HandBrake", "Speed", "Gear", "Rpm"],
    ),
    // Any seat's: who sits and where.
    (tr_key("Seat"), &["Disabled", "Occupant", "SeatOffset"]),
    // A character controller's: walking, jumping, crouching and swimming,
    // climbing, and its camera.
    (
        tr_key("Movement"),
        &[
            "MovementPreset",
            "Movement",
            "WalkSpeed",
            "RunSpeed",
            "SprintSpeed",
            "SprintBuildTime",
            "Acceleration",
            "Deceleration",
            "AutoRotate",
            "TurnSpeed",
            "GroundFriction",
            "PushForce",
            "CollisionMode",
            "LookAround",
            "LookTarget",
            "HandPlacement",
            "FootPlacement",
            "BodyLean",
            "MoveDirection",
            "PlatformStand",
            "Sit",
        ],
    ),
    (
        tr_key("Jumping"),
        &[
            "JumpHeight",
            "GravityScale",
            "MaxJumps",
            "AirControl",
            "WallJump",
            "Jump",
            "JumpCutoff",
            "CoyoteTime",
            "JumpBuffer",
            "TerminalVelocity",
            "HardLandingHeight",
            "LandingRoll",
        ],
    ),
    (
        tr_key("Crouch and Swim"),
        &[
            "CrouchHeight",
            "CrouchSpeedScale",
            "RunSlide",
            "SlideFriction",
            "SwimSpeed",
            "Crouch",
            "SwimVerticalSpeed",
            "SwimDepth",
            "SnowSpeedScale",
        ],
    ),
    (
        tr_key("Climbing"),
        &[
            "ClimbSpeed",
            "WallClimb",
            "MantleHeight",
            "LedgeGrab",
            "ShimmySpeed",
            "PullUpSpeed",
            "SlopeSlide",
            "MaxSlopeAngle",
            "MaxStepHeight",
        ],
    ),
    (
        tr_key("Camera"),
        &[
            "CameraDistance",
            "CameraHeight",
            "EyeHeight",
            "BodyCamera",
            "CameraMinZoomDistance",
            "CameraMaxZoomDistance",
        ],
    ),
    // A mover's own push: what it moves toward or by, and how hard.
    (
        tr_key("Mover"),
        &[
            "Mode",
            "RelativeTo",
            "VectorVelocity",
            "AngularVelocity",
            "Force",
            "Torque",
            "Position",
            "Transform",
            "ApplyAtCenterOfMass",
            "MaxForce",
            "MaxTorque",
            "MaxVelocity",
            "MaxAngularVelocity",
            "Responsiveness",
            "RigidityEnabled",
        ],
    ),
    // A wheel's place, its spring and its grip.
    (
        tr_key("Wheel"),
        &[
            "WheelPart",
            "Position",
            "Orientation",
            "WheelPartOrientation",
            "Radius",
            "Driven",
            "Steers",
            "Brakes",
            "Friction",
            "DustIntensity",
        ],
    ),
    (
        tr_key("Suspension"),
        &[
            "SuspensionRestLength",
            "SuspensionStiffness",
            "SuspensionDamping",
        ],
    ),
    // A Clickable's reach and cursor.
    (tr_key("Click"), &["MaxActivationDistance", "CursorIcon"]),
    // A Mechanism: how it moves, then how players use it.
    (
        tr_key("Mechanism"),
        &[
            "Motion",
            "Pivot",
            "OpenAmount",
            "OpenTime",
            "IsOpen",
            "Openness",
        ],
    ),
    (
        tr_key("Use"),
        &[
            "Interactive",
            "Opens",
            "Prompt",
            "AutoCloseDelay",
            "IsLocked",
            "KeyItem",
            "NeedsPower",
            "IsPowered",
        ],
    ),
    // A Pickup: what collecting it adds, and when it comes back.
    (
        tr_key("Collect"),
        &["Enabled", "Stat", "Amount", "RespawnTime", "IsCollected"],
    ),
    // A title screen: what it says, and whether it holds the player.
    (
        tr_key("Title Screen"),
        &["Title", "Subtitle", "ButtonText", "HoldPlayer", "IsShowing"],
    ),
    // Win or Lose: how a player wins and loses, and what they see.
    (
        tr_key("Win or Lose"),
        &[
            "WinWhen",
            "KnockOuts",
            "WinPart",
            "LoseWhen",
            "Lives",
            "WinText",
            "LoseText",
            "PlayAgain",
            "ButtonText",
            "Winner",
            "Round",
            "IsShowing",
        ],
    ),
    // A Counter: what it counts and its goal.
    (
        tr_key("Counting"),
        &[
            "Label",
            "Stat",
            "Goal",
            "GoalNumber",
            "AtGoal",
            "Message",
            "Total",
            "ReachedBy",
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
            "Layout" | "Look" | "Text" | "Interaction" => {
                crate::style_panel::is_styled(instance.class())
            }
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
            "Water" | "Waves" | "Swell" | "Floating" => matches!(
                instance.class(),
                ClassName::WaterVolume | ClassName::Terrain
            ),
            "Effect" => matches!(
                instance.class(),
                ClassName::ExposureEffect | ClassName::FogEffect | ClassName::BloomEffect
            ),
            "Light" => instance.class().is_light(),
            "Placement" => {
                instance.class().can_stand_free() || instance.class() == ClassName::Attachment
            }
            "Emitter" | "Shape" | "Particles" | "Forces" | "Collisions" | "Flipbook" | "Glow" => {
                instance.class() == ClassName::ParticleEmitter
            }
            "Joint" => {
                instance.class().is_joint()
                    || instance.class().is_mover()
                    || instance.class() == ClassName::WeldConstraint
            }
            "Display" => instance.class().is_joint(),
            "Limits" => matches!(
                instance.class(),
                ClassName::HingeConstraint
                    | ClassName::BallSocketConstraint
                    | ClassName::PrismaticConstraint
                    | ClassName::CylindricalConstraint
            ),
            "Motor" => matches!(
                instance.class(),
                ClassName::HingeConstraint | ClassName::PrismaticConstraint
            ),
            "Slide Motor" | "Turn Motor" => instance.class() == ClassName::CylindricalConstraint,
            "Muscle" => instance.class() == ClassName::BallSocketConstraint,
            "Spring" => instance.class() == ClassName::SpringConstraint,
            "Winch" => instance.class() == ClassName::RopeConstraint,
            "Spawn" => instance.class() == ClassName::SpawnLocation,
            "Health" | "Fall Damage" => instance.class() == ClassName::Health,
            "Prompt" => instance.class() == ClassName::ProximityPrompt,
            "Animation" => matches!(instance.class(), ClassName::Animator | ClassName::Animation),
            "Sequence" => instance.class() == ClassName::Sequence,
            "Movement" | "Jumping" | "Crouch and Swim" | "Climbing" | "Camera" => {
                instance.class().is_character_controller()
            }
            "Driving" | "Steering" | "While Driven" => instance.class() == ClassName::VehicleSeat,
            "Seat" => instance.class().is_seat(),
            "Mover" => instance.class().is_mover(),
            "Wheel" | "Suspension" => instance.class() == ClassName::VehicleWheel,
            "Click" => instance.class() == ClassName::ClickDetector,
            "Mechanism" | "Use" => instance.class() == ClassName::Mechanism,
            "Collect" => instance.class() == ClassName::Pickup,
            "Counting" => instance.class() == ClassName::Counter,
            "Title Screen" => instance.class() == ClassName::TitleScreen,
            "Win or Lose" => instance.class() == ClassName::GameResult,
            // A lens effect's, an Atmosphere's, a light's and a joint's
            // Color are in their own sections, and a Terrain's two
            // switches are in its Terrain section.
            "Appearance" | "Behavior" => {
                instance.class() != ClassName::ParticleEmitter
                    && !instance.class().is_lens_effect()
                    && instance.class() != ClassName::Atmosphere
                    && !instance.class().is_light()
                    && !instance.class().is_joint()
                    && instance.class() != ClassName::Terrain
                    // A WaterVolume's tint and fade are in Water; the rest
                    // of a part's look doesn't apply to it.
                    && (*title != "Appearance" || instance.class() != ClassName::WaterVolume)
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
    // Each property shows once, in the first section that lists it, even
    // where two shown sections name it.
    let mut taken = std::collections::HashSet::new();
    for section in &mut sections {
        section.properties.retain(|(name, _)| taken.insert(*name));
    }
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

/// A part's look rows that a WaterVolume, drawn as water, doesn't use.
const WATER_UNUSED: &[&str] = &[
    "Material",
    "MaterialVariant",
    "BlueprintTexture",
    "Metalness",
    "Roughness",
    "EmissiveColor",
    "Emission",
    "CastShadow",
    "WeatherSurface",
    "TerrainBlend",
    "DetailScale",
];

/// Whether `name` is something `class` works out while the game runs and
/// scripts only read (a Climate's Now section: the temperature, season,
/// day, snow on the ground): shown as text, not as a control to drag.
pub fn is_readout(class: ClassName, name: &str) -> bool {
    class == ClassName::Climate
        && matches!(
            name,
            "Temperature"
                | "CurrentSeason"
                | "SeasonProgress"
                | "Storming"
                | "Year"
                | "DayOfYear"
                | "DayOfSeason"
                | "IsDaytime"
                | "SunriseTime"
                | "SunsetTime"
                | "DaylightHours"
                | "SnowDepth"
                | "CanopySnowDepth"
                | "LeafColor"
                | "LeafFall"
                | "LeafLitter"
        )
}

/// Whether `name` on a `class` is a rare setting, shown in the Advanced
/// section instead of its group (the list Paul approved, 2026-11-10).
pub fn is_advanced(class: ClassName, name: &str) -> bool {
    if let Some(rare) = super::labels::is_rare(class, name) {
        return rare;
    }
    // A WaterVolume is drawn as water: a part's look (material, shine,
    // glow, shadow) doesn't change it, so those fold away under Other.
    if class == ClassName::WaterVolume && WATER_UNUSED.contains(&name) {
        return true;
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
            // A WaterVolume's.
            "FluidAngularDrag",
            // A VehicleSeat's handling fine-tuning, and what it's told and
            // shows while driven (the game sets those).
            "Ackermann",
            "AntiRoll",
            "BodyRoll",
            "Throttle",
            "Steer",
            "HandBrake",
            "Speed",
            "Gear",
            "Rpm",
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
            // Movement's fine-tuning and what scripts set while it plays.
            "SprintBuildTime",
            "TurnSpeed",
            "GroundFriction",
            "PushForce",
            "CollisionMode",
            "LookAround",
            "LookTarget",
            "HandPlacement",
            "FootPlacement",
            "BodyLean",
            "MoveDirection",
            "PlatformStand",
            "Sit",
            // A jump's fine-tuning, and the switch scripts press.
            "Jump",
            "JumpCutoff",
            "CoyoteTime",
            "JumpBuffer",
            "TerminalVelocity",
            "Crouch",
            "SwimVerticalSpeed",
            "SwimDepth",
            "SnowSpeedScale",
            "MaxSlopeAngle",
            "MaxStepHeight",
            "CameraMinZoomDistance",
            "CameraMaxZoomDistance",
        ]
    } else {
        match class {
            // An emitter's bursts and sub-emitting, what it takes from its
            // part, the curves that replace a start and end pair, and how
            // it glows.
            ClassName::ParticleEmitter => &[
                "Locked",
                "EmitOn",
                "EmitCount",
                "Bursts",
                "Duration",
                "SpeedOverLife",
                "VelocityInheritance",
                "SizeOverLife",
                "ColorOverLife",
                "TransparencyOverLife",
                "LightEmission",
                "LightInfluence",
                "Brightness",
            ],
            // What breaks a joint (and how far from a ball socket its two
            // parts start to collide), how water slows a spin, and which
            // input and how many prompts at once.
            class if class.is_joint() || class == ClassName::WeldConstraint => {
                &["BreakForce", "BreakTorque", "CollideBeyond"]
            }
            ClassName::Terrain => &["FluidAngularDrag"],
            ClassName::ProximityPrompt => &["Action", "Exclusivity"],
            // A mover's speed caps; a wheel's model turn and dust; a
            // Mechanism's own prompt.
            class if class.is_mover() => &["MaxVelocity", "MaxAngularVelocity"],
            ClassName::VehicleWheel => &["WheelPartOrientation", "DustIntensity"],
            ClassName::Mechanism => &["Prompt"],
            // How it fades, where it's at and what it plays through.
            ClassName::Sound => &[
                "RollOffMode",
                "TimePosition",
                "TimeLength",
                "SoundGroup",
                "CaptionKind",
            ],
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
/// True if `instance`'s parent is a part.
fn in_part(world: &World, instance: &Instance) -> bool {
    instance
        .parent()
        .and_then(|parent| world.get(parent))
        .is_some_and(|parent| parent.class().is_base_part())
}

/// Whether `class`'s `name` is the running game's state, shown only
/// during Play: a coin taken, a Counter's total, who won and which round,
/// whether a screen shows now.
pub fn only_in_play(class: ClassName, name: &str) -> bool {
    matches!(
        (class, name),
        (ClassName::Pickup, "IsCollected")
            | (ClassName::Counter, "Total" | "ReachedBy")
            | (ClassName::TitleScreen, "IsShowing")
            | (ClassName::GameResult, "Winner" | "Round" | "IsShowing")
    )
}

/// Whether `instance` is inside a part.
fn in_a_part(world: &World, instance: &Instance) -> bool {
    instance
        .parent()
        .and_then(|parent| world.get(parent))
        .is_some_and(|parent| parent.class().is_base_part())
}

pub fn hidden_by(world: &World, instance: &Instance, name: &str) -> bool {
    let off = |parent: &str| instance.property(parent) == Some(&Value::Bool(false));
    let item = |choice: &str| match instance.property(choice) {
        Some(Value::EnumItem(item)) => item.item.as_str(),
        _ => "",
    };
    let zero = |number: &str| instance.property(number).and_then(Value::as_number) == Some(0.0);
    match (instance.class(), name) {
        // A range row's high end is drawn on its low end's row.
        (class, name) if super::values::is_range_high(class, name) => true,
        // A Fighter's Skill is the computer's; the older PlayerControlled
        // shows only while a game made before ControlledBy has it off.
        (ClassName::Fighter, "Skill") => !matches!(
            instance.property("ControlledBy"),
            Some(Value::EnumItem(item)) if item.item == "Computer"
        ),
        (ClassName::Fighter, "PlayerControlled") => !off("PlayerControlled"),
        // A tree line's trees taken away or moved by hand are the Scene
        // View's to keep; its Plant section puts them back.
        (ClassName::SplineScatter, "RemovedSpots" | "MovedSpots") => true,
        // Density is how full a filled inside is.
        (ClassName::SplineScatter, "Density") => off("FillInside"),
        // Simple sun mode is an equinox day at the latitude: the date, the
        // place's longitude, its time zone and north do nothing.
        (ClassName::Lighting, "Date" | "TimeZone" | "GeographicLongitude" | "NorthOffset") => {
            instance
                .property("SunMode")
                .is_some_and(|mode| matches!(mode, Value::EnumItem(item) if item.item == "Simple"))
        }
        // The geographic sun's declination comes from its Date.
        (ClassName::Lighting, "SunDeclination") => instance
            .property("SunMode")
            .is_some_and(|mode| matches!(mode, Value::EnumItem(item) if item.item == "Geographic")),
        (
            ClassName::Lighting,
            "ExposureCompensation"
            | "MinExposure"
            | "ExposureAdaptationSpeed"
            | "ExposureBrightenSpeed"
            | "ExposureDarkKeep"
            | "LocalExposure"
            | "AutoWhiteBalance",
        ) => off("AutoExposure"),
        (ClassName::Lighting, "WhiteBalanceStrength") => {
            off("AutoExposure") || off("AutoWhiteBalance")
        }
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
        (ClassName::Climate, "DayLength" | "EndlessDay" | "EndlessNight") => off("ClockRunning"),
        // An endless daytime or night has no pace.
        (ClassName::Climate, "DaytimeScale") => off("ClockRunning") || !off("EndlessDay"),
        (ClassName::Climate, "NightScale") => off("ClockRunning") || !off("EndlessNight"),
        // The seasons' sun goes with the clock it drives.
        (ClassName::Climate, "SeasonalDaylight") => off("DrivesClock"),
        // Clouds follow the storms, which come with the weather.
        (ClassName::Climate, "DrivesClouds") => off("DrivesWeather"),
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
        // A Terrain's flood level while it floods, the swell's length and
        // way while it has a height, and what floats while the water holds
        // things up.
        (ClassName::Terrain, "WaterLevel") => off("Water"),
        (ClassName::Terrain | ClassName::WaterVolume, "SwellLength" | "SwellDirection") => {
            zero("SwellHeight")
        }
        (
            ClassName::Terrain | ClassName::WaterVolume,
            "WavePhysics" | "FluidDensity" | "FluidDrag" | "FluidAngularDrag",
        ) => off("Buoyancy"),
        // An emitter gives off by its Rate only as an ordinary emitter, and
        // EmitCount only as a sub-emitter; a burst cycle needs bursts, the
        // wind needs drag, bouncing needs collisions, and a flipbook needs
        // its grid.
        (ClassName::ParticleEmitter, "Rate") => item("EmitOn") != "Always",
        (ClassName::ParticleEmitter, "EmitCount") => item("EmitOn") == "Always",
        (ClassName::ParticleEmitter, "Duration") => matches!(
            instance.property("Bursts"),
            Some(Value::NumberSequence(bursts)) if bursts.is_empty()
        ),
        (ClassName::ParticleEmitter, "WindAffectsDrag") => zero("Drag"),
        (ClassName::ParticleEmitter, "Bounce" | "LifetimeLoss") => off("Collides"),
        (
            ClassName::ParticleEmitter,
            "FlipbookMode" | "FlipbookFramerate" | "FlipbookStartRandom",
        ) => item("FlipbookLayout") == "None",
        // A joint's limits while they're on.
        (
            ClassName::HingeConstraint | ClassName::BallSocketConstraint,
            "LowerAngle" | "UpperAngle",
        )
        | (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "LowerLimit") => {
            off("LimitsEnabled")
        }
        (ClassName::CylindricalConstraint, "LowerAngle") => off("AngularLimitsEnabled"),
        (ClassName::BallSocketConstraint, "TwistLowerAngle") => off("TwistLimitsEnabled"),
        (
            ClassName::BallSocketConstraint,
            "SwingUpAngle" | "SwingDownAngle" | "SwingLeftAngle" | "SwingRightAngle",
        ) => off("SwingLimitsEnabled"),
        // What drives a hinge's turn or a slider's slide: only the
        // settings of the motor, servo or spring it is (friction with
        // none).
        (
            ClassName::HingeConstraint | ClassName::CylindricalConstraint,
            "AngularVelocity" | "MotorMaxTorque" | "TargetAngle" | "AngularSpeed"
            | "ServoMaxTorque" | "AngularStiffness" | "AngularDamping" | "AngularFriction",
        ) => {
            let turn = if instance.class() == ClassName::HingeConstraint {
                "ActuatorType"
            } else {
                "AngularActuatorType"
            };
            !drives(item(turn), name)
        }
        (
            ClassName::PrismaticConstraint | ClassName::CylindricalConstraint,
            "Velocity" | "MotorMaxForce" | "TargetPosition" | "Speed" | "ServoMaxForce"
            | "Stiffness" | "Damping" | "Friction",
        ) => !drives(item("ActuatorType"), name),
        (ClassName::RopeConstraint, "WinchTarget" | "WinchSpeed" | "WinchForce") => {
            off("WinchEnabled")
        }
        // How the game draws a joint, while it does.
        (class, "Color" | "Coils" | "Radius" | "Thickness") if class.is_joint() => off("Visible"),
        // A spawn point's team while it isn't for everyone; how soon health
        // comes back while it does; how hard falls hurt while they do.
        (ClassName::SpawnLocation, "TeamColor") => !off("Neutral"),
        (ClassName::Health, "RegenDelay") => zero("RegenRate"),
        (ClassName::Health, "FallDamageThreshold" | "FallDamageScale") => off("FallDamage"),
        // A controller turns to face its way only while it auto-rotates,
        // climbs walls only while it climbs at all, and slows a slide only
        // while it slides from a run; a gearbox's engine
        // speeds need gears; a Mechanism's key needs a lock and its power
        // state a need for power; a one-attachment mover's target is in the
        // world, a two-attachment one follows Attachment B.
        (class, "TurnSpeed") if class.is_character_controller() => off("AutoRotate"),
        (class, "WallClimb") if class.is_character_controller() => zero("ClimbSpeed"),
        // How fast a slide from a run slows, only while it slides at all.
        (class, "SlideFriction") if class.is_character_controller() => off("RunSlide"),
        // A roll out of a hard landing, only while it lands hard at all.
        (class, "LandingRoll") if class.is_character_controller() => zero("HardLandingHeight"),
        // How fast a hang goes along its ledge, only while it hangs at all.
        (class, "ShimmySpeed") if class.is_character_controller() => off("LedgeGrab"),
        // How fast a pull-up from a hang rises, likewise.
        (class, "PullUpSpeed") if class.is_character_controller() => off("LedgeGrab"),
        (ClassName::Mechanism, "KeyItem") => off("IsLocked"),
        (ClassName::Mechanism, "IsPowered") => off("NeedsPower"),
        // A Counter's number only for a number goal, its message only
        // while it shows one.
        (ClassName::Counter, "GoalNumber") => item("Goal") != "Number",
        (ClassName::Counter, "Message") => item("AtGoal") != "ShowMessage",
        // Win or Lose's how-many only for knockouts, its part only for
        // touching one, its button's words only with the button.
        (ClassName::GameResult, "KnockOuts") => item("WinWhen") != "KnockOutEnemies",
        (ClassName::GameResult, "WinPart") => item("WinWhen") != "TouchPart",
        (ClassName::GameResult, "ButtonText") => off("PlayAgain"),
        (ClassName::GameResult, "Lives") => item("LoseWhen") != "LivesRunOut",
        // A Checkpoint in a pad stands players on the pad's top: its own
        // Position counts only out of one, and its reached color only in.
        (ClassName::Checkpoint, "Position") => in_a_part(world, instance),
        (ClassName::Checkpoint, "ReachedColor") => !in_a_part(world, instance),
        (ClassName::AlignPosition, "Position") | (ClassName::AlignOrientation, "Transform") => {
            item("Mode") == "TwoAttachment"
        }
        (ClassName::AlignPosition | ClassName::AlignOrientation, "Attachment1") => {
            item("Mode") == "OneAttachment"
        }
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
        // Only a light in a part sits on it or keeps a place of its own
        // there; sitting on it, its own Position and Orientation do nothing.
        (class, "SitsOnPart") if class.is_light() => !in_part(world, instance),
        (class, "Position" | "Orientation") if class.is_light() => {
            in_part(world, instance) && !off("SitsOnPart")
        }
        // Heard the same everywhere: no place, no fading with distance; an
        // outdoor bed only when it isn't placed.
        (ClassName::Sound, "Position" | "RollOffMinDistance" | "RollOffMode") => off("Spatial"),
        (ClassName::Sound, "Outdoors") => !off("Spatial"),
        (ClassName::Lighting, "ToneMapping" | "BloomEnabled") => off("PostProcessingEnabled"),
        (ClassName::Lighting, "BloomIntensity" | "BloomThreshold") => {
            off("PostProcessingEnabled") || off("BloomEnabled")
        }
        // A road's own record of the poles it stood (`procedural::road_poles`):
        // which spot each stands on, and the spots whose pole was deleted.
        (ClassName::StreetFixture, "RoadSpot")
        | (ClassName::TerrainPath, "PlacedPoles" | "PlacedLights") => true,
        // Separate streetlights while it has streetlights; a light colour
        // only on a piece that shines one.
        (ClassName::TerrainPath, "StreetLightsSeparate") => item("StreetLights") == "None",
        (ClassName::StreetFixture, "LightColor") => {
            let piece = instance
                .property("Piece")
                .and_then(Value::as_str)
                .unwrap_or_default();
            axcenity_procedural::street_kit::make(piece).is_none_or(|piece| piece.lights.is_empty())
        }
        // A road's pole settings while it has poles; the side flip only for
        // separate poles, which pick their side themselves.
        (ClassName::TerrainPath, "UtilityPolesSeparate") => item("UtilityPoles") == "None",
        (ClassName::TerrainPath, "UtilityPolesOtherSide") => {
            item("UtilityPoles") == "None" || off("UtilityPolesSeparate")
        }
        _ => false,
    }
}

/// Whether an actuator of `kind` (None, Motor, Servo or Spring) uses its
/// joint's `name`: a motor its velocity and most force, a servo its
/// target, speed and most force, a spring its target, stiffness and
/// damping, and none its friction.
fn drives(kind: &str, name: &str) -> bool {
    let name = name.strip_prefix("Angular").unwrap_or(name);
    match name {
        "Velocity" | "MotorMaxForce" | "MotorMaxTorque" => kind == "Motor",
        "TargetPosition" | "TargetAngle" => matches!(kind, "Servo" | "Spring"),
        "Speed" | "ServoMaxForce" | "ServoMaxTorque" => kind == "Servo",
        "Stiffness" | "Damping" => kind == "Spring",
        "Friction" => kind == "None",
        _ => true,
    }
}

/// A plain name for `class`'s `name` where its code name, spaced, wouldn't
/// say what it is (untranslated: draw it with `tr`).
pub fn plain_label(class: ClassName, name: &str) -> Option<&'static str> {
    Some(match (class, name) {
        // One row for both ends of what automatic exposure may do.
        (ClassName::WaterVolume, "Color") => tr_key("Tint"),
        (ClassName::TerrainPath, "HillSteps") => tr_key("Steps on steep parts"),
        (ClassName::TerrainPath, "PathEdging") => tr_key("Edging"),
        (ClassName::Fighter, "ControlledBy") => tr_key("Controlled by"),
        (class, "Disabled") if class.is_seat() => tr_key("Enabled"),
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
        (ClassName::Atmosphere, "SunsetWarmth") => tr_key("Warmth"),
        (ClassName::Atmosphere, "SunsetTint") => tr_key("Tint"),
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
        // Water, under Water, Waves, Swell and Floating.
        (ClassName::Terrain, "Water") => tr_key("Flood"),
        (ClassName::Terrain, "WaterLevel") => tr_key("Flood Level"),
        (ClassName::Terrain | ClassName::WaterVolume, name) if water_label(name).is_some() => {
            water_label(name)?
        }
        // An emitter's rows by what they are in their sections.
        (ClassName::ParticleEmitter, "SpreadAngle") => tr_key("Spread"),
        (ClassName::ParticleEmitter, "EmitOn") => tr_key("Emit On"),
        (ClassName::ParticleEmitter, "EmitCount") => tr_key("Count"),
        (ClassName::ParticleEmitter, "Duration") => tr_key("Burst Cycle"),
        (ClassName::ParticleEmitter, "VelocityInheritance") => tr_key("Inherit Speed"),
        (ClassName::ParticleEmitter, "ShapeStyle") => tr_key("Fill"),
        (ClassName::ParticleEmitter, "ShapeInOut") => tr_key("Heading"),
        (ClassName::ParticleEmitter, "RotSpeed") => tr_key("Spin"),
        (ClassName::ParticleEmitter, "SizeOverLife") => tr_key("Size Curve"),
        (ClassName::ParticleEmitter, "ColorOverLife") => tr_key("Color Curve"),
        (ClassName::ParticleEmitter, "TransparencyOverLife") => tr_key("Fade Curve"),
        (ClassName::ParticleEmitter, "SpeedOverLife") => tr_key("Speed Curve"),
        (ClassName::ParticleEmitter, "WindAffectsDrag") => tr_key("Wind Carries"),
        (ClassName::ParticleEmitter, "Collides") => tr_key("Enabled"),
        (ClassName::ParticleEmitter, "LifetimeLoss") => tr_key("Life Lost"),
        (ClassName::ParticleEmitter, "FlipbookLayout") => tr_key("Layout"),
        (ClassName::ParticleEmitter, "FlipbookMode") => tr_key("Mode"),
        (ClassName::ParticleEmitter, "FlipbookFramerate") => tr_key("Frame Rate"),
        (ClassName::ParticleEmitter, "FlipbookStartRandom") => tr_key("Random Start"),
        (ClassName::ParticleEmitter, "LightEmission") => tr_key("Additive"),
        (ClassName::ParticleEmitter, "LightInfluence") => tr_key("Lit by Scene"),
        // A joint's ends, limits and drive.
        (_, "Attachment0") => tr_key("Attachment A"),
        (_, "Attachment1") => tr_key("Attachment B"),
        (ClassName::WeldConstraint, "Part0") => tr_key("Part A"),
        (ClassName::WeldConstraint, "Part1") => tr_key("Part B"),
        (ClassName::HingeConstraint, "LimitsEnabled")
        | (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "LimitsEnabled") => {
            tr_key("Limited")
        }
        (ClassName::HingeConstraint | ClassName::CylindricalConstraint, "LowerAngle") => {
            tr_key("Angle")
        }
        (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "LowerLimit") => {
            tr_key("Travel")
        }
        (ClassName::CylindricalConstraint, "AngularLimitsEnabled") => tr_key("Turn Limited"),
        (ClassName::BallSocketConstraint, "LimitsEnabled") => tr_key("Cone Limit"),
        (ClassName::BallSocketConstraint, "CollideBeyond") => tr_key("Parts Collide Past"),
        (ClassName::BallSocketConstraint, "UpperAngle") => tr_key("Cone Angle"),
        (ClassName::BallSocketConstraint, "TwistLimitsEnabled") => tr_key("Twist Limit"),
        (ClassName::BallSocketConstraint, "TwistLowerAngle") => tr_key("Twist"),
        (ClassName::BallSocketConstraint, "SwingLimitsEnabled") => tr_key("Swing Limits"),
        (ClassName::BallSocketConstraint, "SwingUpAngle") => tr_key("Swing Up"),
        (ClassName::BallSocketConstraint, "SwingDownAngle") => tr_key("Swing Down"),
        (ClassName::BallSocketConstraint, "SwingLeftAngle") => tr_key("Swing Left"),
        (ClassName::BallSocketConstraint, "SwingRightAngle") => tr_key("Swing Right"),
        (ClassName::BallSocketConstraint, "AngularStiffness") => tr_key("Stiffness"),
        (ClassName::BallSocketConstraint, "AngularDamping") => tr_key("Damping"),
        (ClassName::BallSocketConstraint, "TargetOrientation") => tr_key("Target Pose"),
        (ClassName::HingeConstraint, "ActuatorType") => tr_key("Drive"),
        (ClassName::PrismaticConstraint, "ActuatorType") => tr_key("Drive"),
        (ClassName::CylindricalConstraint, "ActuatorType" | "AngularActuatorType") => {
            tr_key("Drive")
        }
        (ClassName::HingeConstraint | ClassName::CylindricalConstraint, name)
            if turn_label(name).is_some() =>
        {
            turn_label(name)?
        }
        (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "MotorMaxForce")
        | (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "ServoMaxForce") => {
            tr_key("Max Force")
        }
        (ClassName::SpringConstraint, "MinLength") => tr_key("Length Limits"),
        (ClassName::RopeConstraint, "WinchEnabled") => tr_key("Enabled"),
        (ClassName::RopeConstraint, "WinchTarget") => tr_key("Target Length"),
        (ClassName::RopeConstraint, "WinchSpeed") => tr_key("Speed"),
        (ClassName::RopeConstraint, "WinchForce") => tr_key("Max Force"),
        (class, "Visible") if class.is_joint() => tr_key("Drawn in Game"),
        // A spawn point's, a health's and a prompt's.
        (ClassName::SpawnLocation, "Neutral") => tr_key("Any Team"),
        (ClassName::SpawnLocation, "TeamColor") => tr_key("Team Color"),
        (ClassName::SpawnLocation, "Duration") => tr_key("Spawn Shield"),
        (ClassName::Health, "RegenRate") => tr_key("Regen Rate"),
        (ClassName::Health, "RegenDelay") => tr_key("Regen Delay"),
        (ClassName::Health, "FallDamage") => tr_key("Enabled"),
        (ClassName::Health, "FallDamageThreshold") => tr_key("Safe Speed"),
        (ClassName::Health, "FallDamageScale") => tr_key("Damage Scale"),
        (ClassName::Health, "HealthDisplayDistance") => tr_key("Bar Distance"),
        (ClassName::ProximityPrompt, "ActionText") => tr_key("Action Text"),
        (ClassName::ProximityPrompt, "ObjectText") => tr_key("Object Text"),
        (ClassName::ProximityPrompt, "HoldDuration") => tr_key("Hold Time"),
        (ClassName::ProximityPrompt, "MaxActivationDistance") => tr_key("Reach"),
        (ClassName::ProximityPrompt, "RequiresLineOfSight") => tr_key("Line of Sight"),
        (ClassName::ProximityPrompt, "Action") => tr_key("Input Action"),
        (ClassName::ProximityPrompt, "PromptStyle") => tr_key("Look (Prompt Style)"),
        // A character controller's rows by what they are in their sections.
        (class, name) if class.is_character_controller() && controller_label(name).is_some() => {
            controller_label(name)?
        }
        // A VehicleSeat's and a wheel's.
        (ClassName::VehicleSeat, "IdleRpm") => tr_key("Engine Speed"),
        (ClassName::VehicleSeat, "BrakeStrength") => tr_key("Brakes"),
        (ClassName::VehicleSeat, "SteerAtSpeed") => tr_key("High-Speed Steer"),
        (ClassName::VehicleSeat, "SteeringWheel") => tr_key("Steering Wheel"),
        (ClassName::VehicleSeat, "SteeringRatio") => tr_key("Steering Ratio"),
        (ClassName::VehicleWheel, "WheelPart") => tr_key("Part"),
        (ClassName::VehicleWheel, "WheelPartOrientation") => tr_key("Part Turn"),
        (ClassName::VehicleWheel, "SuspensionRestLength") => tr_key("Rest Length"),
        (ClassName::VehicleWheel, "SuspensionStiffness") => tr_key("Stiffness"),
        (ClassName::VehicleWheel, "SuspensionDamping") => tr_key("Damping"),
        (ClassName::VehicleWheel, "DustIntensity") => tr_key("Dust"),
        // A mover's target and push.
        (class, "VectorVelocity") if class.is_mover() => tr_key("Velocity"),
        (class, "ApplyAtCenterOfMass") if class.is_mover() => tr_key("At Center of Mass"),
        (class, "RigidityEnabled") if class.is_mover() => tr_key("Rigid"),
        (ClassName::AlignPosition, "Position") | (ClassName::AlignOrientation, "Transform") => {
            tr_key("Target")
        }
        (ClassName::ClickDetector, "MaxActivationDistance") => tr_key("Reach"),
        // A Mechanism's switches by what they say.
        (ClassName::Mechanism, "IsOpen") => tr_key("Open"),
        (ClassName::Mechanism, "IsLocked") => tr_key("Locked"),
        (ClassName::Mechanism, "IsPowered") => tr_key("Powered"),
        (ClassName::Mechanism, "AutoCloseDelay") => tr_key("Auto Close"),
        // A coin's and a Counter's settings in plain words.
        (ClassName::Pickup, "RespawnTime") => tr_key("Comes Back After"),
        (ClassName::Pickup, "IsCollected") => tr_key("Collected"),
        (ClassName::Counter, "Stat") => tr_key("Counts"),
        (ClassName::Counter, "GoalNumber") => tr_key("Number"),
        (ClassName::Counter, "AtGoal") => tr_key("At the Goal"),
        (ClassName::Counter, "ReachedBy") => tr_key("Reached By"),
        (ClassName::TitleScreen, "HoldPlayer") => tr_key("Hold the Player Until Start"),
        (ClassName::TitleScreen, "IsShowing") => tr_key("Showing"),
        (ClassName::GameResult, "WinWhen") => tr_key("You Win When"),
        (ClassName::GameResult, "KnockOuts") => tr_key("Enemies to Beat (0 = all)"),
        (ClassName::GameResult, "WinPart") => tr_key("Part to Touch"),
        (ClassName::GameResult, "LoseWhen") => tr_key("You Lose When"),
        (ClassName::Checkpoint, "ReachedColor") => tr_key("Color When Reached"),
        (ClassName::GameResult, "PlayAgain") => tr_key("Play Again Button"),
        (ClassName::GameResult, "IsShowing") => tr_key("Showing"),
        // A UI element's colors and transparencies in Look and Text.
        (class, name) if crate::style_panel::is_styled(class) && ui_label(name).is_some() => {
            ui_label(name)?
        }
        _ => return None,
    })
}

/// A Terrain's or WaterVolume's water rows by what they are in their
/// sections (Water, Waves, Swell, Floating).
fn water_label(name: &str) -> Option<&'static str> {
    Some(match name {
        "WaterColor" => tr_key("Color"),
        "WaterClarity" => tr_key("Clarity"),
        "WaterTurbidity" => tr_key("Turbidity"),
        "TurbidityColor" => tr_key("Silt Color"),
        "WaterCurrent" => tr_key("Current"),
        "WaveHeight" | "SwellHeight" => tr_key("Height"),
        "WaveLength" | "SwellLength" => tr_key("Length"),
        "WaveSpeed" => tr_key("Speed"),
        "WaveDirection" | "SwellDirection" => tr_key("Direction"),
        "WaveVariation" => tr_key("Variety"),
        "WavePhysics" => tr_key("Ride Waves"),
        "FluidDensity" => tr_key("Density"),
        "FluidDrag" => tr_key("Drag"),
        "FluidAngularDrag" => tr_key("Spin Drag"),
        _ => return None,
    })
}

/// A hinge's (or a cylindrical joint's turn's) drive rows, in the Motor
/// section.
fn turn_label(name: &str) -> Option<&'static str> {
    Some(match name {
        "AngularVelocity" => tr_key("Spin Speed"),
        "MotorMaxTorque" | "ServoMaxTorque" => tr_key("Max Torque"),
        "TargetAngle" => tr_key("Target Angle"),
        "AngularSpeed" => tr_key("Turn Speed"),
        "AngularStiffness" => tr_key("Stiffness"),
        "AngularDamping" => tr_key("Damping"),
        "AngularFriction" => tr_key("Friction"),
        _ => return None,
    })
}

/// A character controller's rows, in Movement, Jumping, Crouch and Swim,
/// Climbing and Camera.
fn controller_label(name: &str) -> Option<&'static str> {
    Some(match name {
        // The mode it's in now (Walk, Run, Crouch): "Movement" again under
        // the Movement heading read twice.
        "Movement" => tr_key("Mode"),
        "CrouchSpeedScale" => tr_key("Crouch Speed"),
        "SnowSpeedScale" => tr_key("Snow Slowdown"),
        "SwimVerticalSpeed" => tr_key("Dive Speed"),
        "JumpCutoff" => tr_key("Short Hop"),
        "TerminalVelocity" => tr_key("Max Fall Speed"),
        "MaxSlopeAngle" => tr_key("Max Slope"),
        "MaxStepHeight" => tr_key("Max Step"),
        "CameraMinZoomDistance" => tr_key("Zoom"),
        "CameraDistance" => tr_key("Distance"),
        "CameraHeight" => tr_key("Height"),
        _ => return None,
    })
}

/// A UI element's rows in its Look and Text sections.
fn ui_label(name: &str) -> Option<&'static str> {
    Some(match name {
        "BackgroundColor" => tr_key("Background"),
        "BackgroundTransparency" => tr_key("Transparency"),
        "ImageTransparency" => tr_key("Image Fade"),
        "TextColor" => tr_key("Color"),
        "TextTransparency" => tr_key("Transparency"),
        "TextSize" => tr_key("Size"),
        "TextScaled" => tr_key("Scale to Fit"),
        _ => return None,
    })
}
