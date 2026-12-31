//! The control for each type of property value: numbers, vectors, colours,
//! CFrames, enums, physical properties and the rest.

use super::*;
use axcenity_editor_kit::numeric;
use axcenity_locale::tr;

/// Where [`math_box`] notes what was typed into each axis this frame, for
/// [`show_many`] to apply to each selected object's own value.
fn typed_id() -> egui::Id {
    egui::Id::new("properties typed math")
}

/// What was typed into each axis's box (X, Y, Z; a number's is X) since
/// the last call, forgetting it.
pub(super) fn take_typed(ui: &egui::Ui) -> [Option<Change>; 3] {
    ui.data_mut(|d| d.remove_temp(typed_id()))
        .unwrap_or_default()
}

/// Adds a number box over `current` that takes typed math (`number_math`)
/// and notes a typed change for `axis`. True if its value changed.
fn math_box(ui: &mut egui::Ui, axis: usize, drag: egui::DragValue<'_>, current: f64) -> bool {
    let (response, typed) = axcenity_editor_kit::number_math::add(ui, drag, current);
    noted(ui, axis, typed);
    response
        .on_hover_text(axcenity_locale::tr(
            "Drag, or type a value or math such as 10+2.5. Type +=, -=, *= or /= (such as \
             +=5) to change each selected object's own value.",
        ))
        .changed()
}

/// [`math_box`] for a length: it shows the value in the unit chosen for
/// lengths, and a number typed without a unit is in that unit.
fn length_box(ui: &mut egui::Ui, axis: usize, drag: egui::DragValue<'_>, current: f64) -> bool {
    let (response, typed) = axcenity_editor_kit::number_math::add_length(ui, drag, current);
    noted(ui, axis, typed);
    response
        .on_hover_text(axcenity_locale::tr(
            "Drag, or type a length or math such as 2.5+1. A number without a unit is in the \
             unit chosen in Settings > Viewport > Units, and 30cm, 2m or 6' works too. Type \
             +=, -=, *= or /= to change each selected object's own value.",
        ))
        .changed()
}

/// Notes `typed` (what was typed into `axis`'s box) for [`take_typed`].
fn noted(ui: &egui::Ui, axis: usize, typed: Option<Change>) {
    if let Some(change) = typed {
        ui.data_mut(|d| {
            let noted: &mut [Option<Change>; 3] = d.get_temp_mut_or_default(typed_id());
            noted[axis] = Some(change);
        });
    }
}

/// A vector's `count` axis boxes in equal columns across the rest of the
/// row, all on one line so they line up row after row and end where the
/// other boxes end (inspector overhaul: a wrapped axis overlapped the row
/// below); stacked one under another where the column is too narrow.
/// `axis` draws the box for one axis.
fn axis_columns(ui: &mut egui::Ui, count: usize, mut axis: impl FnMut(&mut egui::Ui, usize)) {
    let room = numeric::row_room(ui);
    let each = ((room - AXIS_GAP * (count as f32 - 1.0)) / count as f32).floor();
    let height = ui.spacing().interact_size.y;
    // A grid's first frame measures with no room at all: stacking then
    // would leave the row that tall from then on.
    if each >= MIN_AXIS_WIDTH || ui.is_sizing_pass() {
        let each = each.max(MIN_AXIS_WIDTH);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = AXIS_GAP;
            for index in 0..count {
                ui.allocate_ui_with_layout(
                    egui::vec2(each, height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        // A long number is cut at its column's edge.
                        let mut clip = ui.clip_rect();
                        clip.max.x = clip.max.x.min(ui.max_rect().right());
                        ui.set_clip_rect(clip);
                        ui.set_max_width(each);
                        ui.spacing_mut().interact_size.x = each;
                        ui.spacing_mut().button_padding.x = 3.0;
                        axis(ui, index);
                    },
                );
            }
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().interact_size.x = room;
            for index in 0..count {
                axis(ui, index);
            }
        });
    }
}

/// The space between two axis boxes.
const AXIS_GAP: f32 = 4.0;

/// The narrowest an axis box gets before the axes stack.
const MIN_AXIS_WIDTH: f32 = 40.0;

/// Whether `name` is one of a UI element's transparencies, each from 0
/// (solid) to 1 (invisible).
pub(super) fn is_ui_transparency(name: &str) -> bool {
    matches!(
        name,
        "BackgroundTransparency" | "TextTransparency" | "ImageTransparency"
    )
}

/// How fast a number property drags and the values it may be typed or
/// dragged to, for the properties that have limits.
pub(super) fn number_limits(name: &str) -> Option<(f64, std::ops::RangeInclusive<f64>)> {
    Some(match name {
        // These only make sense from 0 to 1 (a part's Transparency too:
        // 5 or -1 was taken as typed, QA-015).
        "Metalness" | "Roughness" | "AmbientOcclusionStrength" | "Volume" | "Transparency" => {
            (0.01, 0.0..=1.0)
        }
        "PlaybackSpeed" => (0.01, 0.01..=20.0),
        // SoundService's weather sound volumes: 1 as built, 0 off, past 1
        // only louder, to 4 (`sim::weather_sounds`).
        "WeatherVolume" | "RainVolume" | "SnowVolume" | "WindVolume" | "ThunderVolume" => {
            (0.01, 0.0..=4.0)
        }
        "RollOffMinDistance" | "RollOffMaxDistance" => (1.0, 0.0..=100_000.0),
        "NormalStrength" | "EmissiveStrength" | "TextSize" => (0.01, 0.0..=f64::INFINITY),
        "DesignWidth" | "DesignHeight" => (1.0, 1.0..=10_000.0),
        // A ColorCorrectionEffect's split toning balance and curve.
        "Balance" | "Curve" => (0.01, -1.0..=1.0),
        "CurvePivot" => (0.01, 0.0..=1.0),
        // An Atmosphere's height fog.
        "FogDensity" => (0.01, 0.0..=100.0),
        "FogFalloff" => (0.5, 0.1..=10_000.0),
        "FogStart" => (1.0, 0.0..=f64::INFINITY),
        _ => return None,
    })
}

/// A SoundService weather sound's volume: a share of the sound as built
/// (100 %), up to 400 %.
fn is_weather_volume(name: &str) -> bool {
    matches!(
        name,
        "WeatherVolume" | "RainVolume" | "SnowVolume" | "WindVolume" | "ThunderVolume"
    )
}

/// How a number row with no limits of its own is drawn as a scrub box
/// (inspector overhaul, Paul 2026-12-24: every number in a column looks
/// alike, its unit inside the box).
#[derive(Clone, Copy, Debug)]
pub(super) struct ScrubRule {
    /// What a drag covers, in what's stored (units, for a length).
    pub range: [f64; 2],
    /// Shown inside the box at its right; a length shows the unit chosen
    /// for lengths instead.
    pub unit: &'static str,
    pub scale: numeric::Scale,
    /// Stored in units, shown in the unit chosen for lengths.
    pub length: bool,
    /// How many of what's stored one shown is (60: seconds shown as
    /// minutes), when it isn't a length.
    pub per: f64,
}

const fn rule(range: [f64; 2], unit: &'static str, scale: numeric::Scale) -> ScrubRule {
    ScrubRule {
        range,
        unit,
        scale,
        length: false,
        per: 1.0,
    }
}

/// The scrub box for `class`'s `name`, where it has one.
pub(super) fn scrub_rule(class: ClassName, name: &str) -> Option<ScrubRule> {
    use numeric::Scale::{Linear, Log, Open, Whole};
    Some(match (class, name) {
        // The sun in lux, from a dim overcast to beyond full noon sun.
        (ClassName::Lighting, "SunIlluminance") => rule([0.0, 150_000.0], "lux", Log),
        (ClassName::Lighting, "ShadowDistance") => ScrubRule {
            length: true,
            ..rule([0.0, 5_000.0], "", Log)
        },
        (ClassName::Lighting, "EnvironmentIntensity") => rule([0.0, 4.0], "", Linear),
        (ClassName::Lighting, "BloomIntensity") => rule([0.0, 2.0], "", Linear),
        (ClassName::Lighting, "BloomThreshold") => rule([0.0, 4.0], "", Linear),
        // An Atmosphere's height fog.
        (ClassName::Atmosphere, "FogDensity") => rule([0.0, 100.0], "", Log),
        (ClassName::Atmosphere, "FogFalloff") => ScrubRule {
            length: true,
            ..rule([0.1, 10_000.0], "", Log)
        },
        // The height (world Y) it's thickest at and below.
        (ClassName::Atmosphere, "FogHeight") => ScrubRule {
            length: true,
            ..rule([-1_000.0, 1_000.0], "", Linear)
        },
        (ClassName::Atmosphere, "FogStart") => ScrubRule {
            length: true,
            ..rule([0.0, 100_000.0], "", Log)
        },
        // How long the weather takes to change, and how long a footprint
        // stays, in seconds; shares from 0 to 1.
        (ClassName::Weather, "TransitionTime") => rule([0.0, 120.0], "s", Log),
        (ClassName::Weather, "FootprintFadeTime") => rule([0.0, 600.0], "s", Log),
        (ClassName::Weather, "Lightning" | "OpenSnowShare" | "CanopySnowShare" | "Icicles") => {
            rule([0.0, 1.0], "", Linear)
        }
        // A grade's shifts, about none.
        (ClassName::ColorCorrectionEffect, "Brightness" | "Contrast" | "Saturation") => {
            rule([-1.0, 1.0], "", Linear)
        }
        // Where and how much a lens blurs.
        (ClassName::DepthOfFieldEffect, "FocusDistance") => ScrubRule {
            length: true,
            ..rule([0.0, 10_000.0], "", Log)
        },
        (ClassName::DepthOfFieldEffect, "InFocusRadius") => ScrubRule {
            length: true,
            ..rule([0.0, 1_000.0], "", Log)
        },
        (ClassName::DepthOfFieldEffect, "NearIntensity" | "FarIntensity") => {
            rule([0.0, 1.0], "", Linear)
        }
        (ClassName::DepthOfFieldEffect, "BladeRotation") => rule([0.0, 360.0], "°", Linear),
        (ClassName::Clouds, "Speed") => rule([0.0, 500.0], "units/s", Log),
        // A Weathering: shares from 0 to 1, and how high damp climbs.
        (ClassName::Weathering, "Age" | "Moss" | "Damp" | "Rust" | "PeelingPaint" | "Grime") => {
            rule([0.0, 1.0], "", Linear)
        }
        (ClassName::Weathering, "DampHeight") => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        (ClassName::OutlineEffect, "Thickness") => rule([0.0, 10.0], "px", Linear),
        // A Season's time of year and the plants' look, 0 to 1.
        (
            ClassName::Season,
            "Progress" | "Strength" | "LeafColor" | "LeafFall" | "Dryness" | "Freshness"
            | "LeafLitter" | "LitterFreshness" | "FallingLeaves",
        ) => rule([0.0, 1.0], "", Linear),
        // A Climate: days, degrees Celsius, snow in lengths and shares.
        (ClassName::Climate, "Day") => rule([0.0, 1_000.0], "days", Log),
        // Stored in seconds, shown in minutes (Paul 2026-12-24: a day's
        // length in minutes).
        (ClassName::Climate, "DayLength") => ScrubRule {
            per: 60.0,
            ..rule([6.0, 86_400.0], "min", Log)
        },
        (ClassName::Climate, "DaysPerYear") => rule([1.0, 365.0], "days", Log),
        (ClassName::Climate, "DaytimeScale" | "NightScale") => rule([0.1, 10.0], "×", Log),
        (ClassName::Climate, "SunriseTime" | "SunsetTime" | "DaylightHours") => {
            rule([0.0, 24.0], "h", Linear)
        }
        (ClassName::Climate, "TransitionDays" | "FrontDays") => rule([0.0, 60.0], "days", Log),
        (ClassName::Climate, "FrontStrength") => rule([0.0, 20.0], "°C", Linear),
        (ClassName::Climate, "RainSnowTemperature") => rule([-10.0, 10.0], "°C", Linear),
        (ClassName::Climate, "SleetBand") => rule([0.0, 5.0], "°C", Linear),
        (ClassName::Climate, "LeafTurnTemperature") => rule([-10.0, 30.0], "°C", Linear),
        (ClassName::Climate, "Temperature") => rule([-40.0, 50.0], "°C", Linear),
        (ClassName::Climate, "BudBurstWarmth") => rule([0.0, 200.0], "°C·days", Log),
        (ClassName::Climate, "LapseRate") => rule([0.0, 2.0], "°C", Linear),
        (ClassName::Climate, "MaxSnowDepth" | "SnowDepth" | "CanopySnowDepth") => ScrubRule {
            length: true,
            ..rule([0.0, 2.0], "", Linear)
        },
        (ClassName::Climate, "MeltRate") => rule([0.0, 0.02], "units/°C·h", Open),
        (ClassName::Climate, "SunMelt") => rule([0.0, 5.0], "×", Linear),
        // Snow laid an hour of full snowfall, and the ground's wetness
        // dried an hour (rates, open-ended: no fill).
        (ClassName::Climate, "SnowfallRate") => rule([0.0, 1.0], "units/h", Open),
        (ClassName::Climate, "DryingRate") => ScrubRule {
            per: 0.01,
            ..rule([0.0, 1.0], "%/h", Open)
        },
        (
            ClassName::Climate,
            "StormVariance" | "CanopyMelt" | "LeafTurnRate" | "LeafFallRate" | "LitterDecay"
            | "SeasonProgress" | "LeafColor" | "LeafFall" | "LeafLitter",
        ) => rule([0.0, 1.0], "", Linear),
        (ClassName::ClimateSeason, "Length") => season_length(false),
        (ClassName::ClimateSeason, "PrecipitationChance") => rule([0.0, 1.0], "", Linear),
        // A lamp: how bright, how far and how wide.
        (class, "Brightness") if class.is_light() => rule([0.0, 10.0], "", Open),
        (class, "Lumens") if class.is_light() => rule([0.0, 100_000.0], "lm", Log),
        (class, "Range") if class.is_light() => ScrubRule {
            length: true,
            ..rule([0.0, 1_000.0], "", Log)
        },
        (class, "Temperature") if class.is_light() => rule(
            [
                axcenity_core::photometry::KELVIN_RANGE[0],
                axcenity_core::photometry::KELVIN_RANGE[1],
            ],
            "K",
            Log,
        ),
        (ClassName::SpotLight, "Angle") => rule([0.0, 180.0], "°", Linear),
        (ClassName::SpotLight, "ConeSoftness") => rule([0.0, 1.0], "", Linear),
        (ClassName::RectLight, "Width" | "Height") => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        (class, "ShadowStart" | "SourceRadius") if class.is_light() => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        (ClassName::Sound, "TimePosition") => rule([0.0, 3_600.0], "s", Log),
        // The world's pull, its decal cap, and how far parts blend into
        // the ground.
        (ClassName::Workspace, "Gravity") => rule([0.0, 1_000.0], "units/s²", Log),
        (ClassName::Workspace, "MaxSpawnedDecals") => rule([0.0, 10_000.0], "", Log),
        (class, "TerrainBlend") if class.is_base_part() => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        // The SoundService's volumes, 0 to 1.
        (
            ClassName::SoundService,
            "FootstepVolume" | "WeatherVolume" | "RainVolume" | "SnowVolume" | "ThunderVolume"
            | "WindVolume",
        ) => rule([0.0, 1.0], "", Linear),
        // A probe's spacing and the band it fades in over.
        (ClassName::LightProbeVolume | ClassName::ReflectionProbe, "Spacing" | "BlendDistance") => {
            ScrubRule {
                length: true,
                ..rule([0.0, 100.0], "", Log)
            }
        }
        (ClassName::GearConstraint, "Ratio") => rule([-10.0, 10.0], "", Linear),
        // The lens effects' last plain numbers.
        (ClassName::VignetteEffect, "Size") => rule([0.0, 1.0], "", Linear),
        (ClassName::FilmGrainEffect, "Size") => rule([0.0, 8.0], "px", Linear),
        (ClassName::MotionBlurEffect, "CameraBlur") => rule([0.0, 1.0], "", Linear),
        (ClassName::SunRaysEffect, "Spread") | (ClassName::LensFlareEffect, "Dirt") => {
            rule([0.0, 1.0], "", Linear)
        }
        // Water: how high it floods, how far down shows, its waves and
        // swell in lengths and degrees, and what floats in it.
        (ClassName::Terrain, "WaterLevel") => ScrubRule {
            length: true,
            ..rule([-1_000.0, 1_000.0], "", Linear)
        },
        (
            ClassName::Terrain | ClassName::WaterVolume,
            "WaterClarity" | "WaveHeight" | "WaveLength" | "SwellHeight" | "SwellLength",
        ) => ScrubRule {
            length: true,
            ..rule([0.0, 1_000.0], "", Log)
        },
        (ClassName::Terrain | ClassName::WaterVolume, "WaveSpeed") => rule([0.0, 4.0], "", Linear),
        (ClassName::Terrain | ClassName::WaterVolume, "WaveDirection" | "SwellDirection") => {
            rule([0.0, 360.0], "°", Linear)
        }
        (ClassName::Terrain | ClassName::WaterVolume, "WaveVariation") => {
            rule([0.0, 1.0], "", Linear)
        }
        (
            ClassName::Terrain | ClassName::WaterVolume,
            "WaterTurbidity" | "DepthTint" | "Disturbance",
        ) => rule([0.0, 1.0], "", Linear),
        (ClassName::TerrainLayer, "ShoreWetness") => ScrubRule {
            length: true,
            ..rule([0.0, 16.0], "", Linear)
        },
        (ClassName::Terrain | ClassName::WaterVolume, "FluidDensity") => rule([0.0, 10.0], "", Log),
        (ClassName::Terrain | ClassName::WaterVolume, "FluidDrag" | "FluidAngularDrag") => {
            rule([0.0, 20.0], "", Log)
        }
        (ClassName::WaterVolume, "Priority") => rule([-10.0, 10.0], "", Whole),
        // An emitter: how many a second, how long, how fast and how wide,
        // and its particles' turn, spin and flipbook.
        (ClassName::ParticleEmitter, "Rate") => rule([0.0, 1_000.0], "/s", Open),
        (ClassName::ParticleEmitter, "EmitCount") => rule([0.0, 1_000.0], "", Log),
        (ClassName::ParticleEmitter, "Lifetime" | "Duration") => rule([0.0, 60.0], "s", Log),
        (ClassName::ParticleEmitter, "Speed") => rule([0.0, 500.0], "units/s", Log),
        (ClassName::ParticleEmitter, "SpreadAngle") => rule([0.0, 180.0], "°", Linear),
        (ClassName::ParticleEmitter, "VelocityInheritance" | "Bounce" | "LifetimeLoss") => {
            rule([0.0, 1.0], "", Linear)
        }
        (ClassName::ParticleEmitter, "Drag") => rule([0.0, 20.0], "", Log),
        (ClassName::ParticleEmitter, "Size" | "SizeEnd") => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        (ClassName::ParticleEmitter, "Rotation") => rule([-180.0, 180.0], "°", Linear),
        (ClassName::ParticleEmitter, "RotSpeed") => rule([-720.0, 720.0], "°/s", Linear),
        (ClassName::ParticleEmitter, "FlipbookFramerate") => rule([0.0, 60.0], "fps", Linear),
        (ClassName::ParticleEmitter, "LightEmission" | "LightInfluence") => {
            rule([0.0, 1.0], "", Linear)
        }
        (ClassName::ParticleEmitter, "Brightness") => rule([0.0, 10.0], "", Open),
        // A joint's lengths, angles, speeds and strengths, and how the game
        // draws it; what breaks it (0 never).
        (
            ClassName::RopeConstraint | ClassName::RodConstraint | ClassName::SpringConstraint,
            "Length" | "FreeLength" | "WinchTarget",
        ) => ScrubRule {
            length: true,
            ..rule([0.0, 1_000.0], "", Log)
        },
        (ClassName::BallSocketConstraint, "UpperAngle") => rule([0.0, 180.0], "°", Linear),
        // How far from the joint its two parts start to collide (0 never).
        (ClassName::BallSocketConstraint, "CollideBeyond") => ScrubRule {
            length: true,
            ..rule([0.0, 20.0], "", Linear)
        },
        (
            ClassName::BallSocketConstraint,
            "SwingUpAngle" | "SwingDownAngle" | "SwingLeftAngle" | "SwingRightAngle",
        ) => rule([0.0, 180.0], "°", Linear),
        (class, "TargetAngle") if class.is_joint() => rule([-180.0, 180.0], "°", Linear),
        (class, "TargetPosition") if class.is_joint() => ScrubRule {
            length: true,
            ..rule([-50.0, 50.0], "", Linear)
        },
        (class, "Velocity" | "Speed" | "WinchSpeed") if class.is_joint() => {
            rule([0.0, 100.0], "units/s", Log)
        }
        (class, "AngularVelocity" | "AngularSpeed") if class.is_joint() => {
            rule([0.0, 50.0], "rad/s", Log)
        }
        (
            class,
            "MotorMaxForce" | "ServoMaxForce" | "MotorMaxTorque" | "ServoMaxTorque" | "WinchForce"
            | "Stiffness" | "Damping" | "Friction" | "AngularStiffness" | "AngularDamping"
            | "AngularFriction" | "BreakForce" | "BreakTorque",
        ) if class.is_joint() || class == ClassName::WeldConstraint => {
            rule([0.0, 1_000_000.0], "", Log)
        }
        (ClassName::SpringConstraint, "Coils") => rule([0.0, 32.0], "", Linear),
        (class, "Radius" | "Thickness") if class.is_joint() => ScrubRule {
            length: true,
            ..rule([0.0, 10.0], "", Log)
        },
        // A spawn point's shield, in seconds.
        (ClassName::SpawnLocation, "Duration") => rule([0.0, 60.0], "s", Log),
        // Health: how much, how fast it comes back, how hard falls hurt
        // and how far its bar shows.
        (ClassName::Health, "MaxHealth" | "Health") => rule([0.0, 1_000.0], "", Log),
        (ClassName::Health, "RegenRate") => rule([0.0, 100.0], "/s", Log),
        (ClassName::Health, "RegenDelay") => rule([0.0, 60.0], "s", Log),
        (ClassName::Health, "FallDamageThreshold") => rule([0.0, 500.0], "units/s", Log),
        (ClassName::Health, "FallDamageScale") => rule([0.0, 10.0], "", Linear),
        (ClassName::Health, "HealthDisplayDistance") => ScrubRule {
            length: true,
            ..rule([0.0, 1_000.0], "", Log)
        },
        // A VehicleSeat: speeds, pushes and brakes, engine speeds, and its
        // steering in degrees and shares.
        (ClassName::VehicleSeat, "MaxSpeed") => rule([0.0, 500.0], "units/s", Log),
        (ClassName::VehicleSeat, "Torque" | "BrakeStrength") => {
            rule([0.0, 1_000.0], "units/s²", Log)
        }
        (ClassName::VehicleSeat, "Gears") => rule([0.0, 10.0], "", Whole),
        (ClassName::VehicleSeat, "SteerAngle") => rule([0.0, 90.0], "°", Linear),
        (ClassName::VehicleSeat, "TurnSpeed") => rule([0.0, 720.0], "°/s", Log),
        (ClassName::VehicleSeat, "Ackermann" | "SteerAtSpeed" | "BodyRoll") => {
            rule([0.0, 1.0], "", Linear)
        }
        (ClassName::VehicleSeat, "AntiRoll") => rule([0.0, 1_000.0], "", Log),
        (ClassName::VehicleSeat, "Throttle" | "Steer") => rule([-1.0, 1.0], "", Linear),
        (ClassName::VehicleSeat, "Speed") => rule([-500.0, 500.0], "units/s", Linear),
        (ClassName::VehicleSeat, "Gear") => rule([-1.0, 10.0], "", Whole),
        (ClassName::VehicleSeat, "Rpm") => rule([0.0, 10_000.0], "rpm", Linear),
        // A character controller: speeds, heights, times and shares.
        (
            class,
            "WalkSpeed" | "RunSpeed" | "SprintSpeed" | "SwimSpeed" | "SwimVerticalSpeed"
            | "ClimbSpeed" | "ShimmySpeed" | "PullUpSpeed" | "TerminalVelocity",
        ) if class.is_character_controller() => rule([0.0, 200.0], "units/s", Log),
        (class, "Acceleration" | "Deceleration") if class.is_character_controller() => {
            rule([0.0, 1_000.0], "units/s²", Log)
        }
        (
            class,
            "JumpHeight" | "MaxStepHeight" | "CrouchHeight" | "MantleHeight" | "CameraDistance"
            | "CameraHeight" | "EyeHeight",
        ) if class.is_character_controller() => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        (
            class,
            "AirControl" | "CrouchSpeedScale" | "SnowSpeedScale" | "SwimDepth" | "JumpCutoff",
        ) if class.is_character_controller() => rule([0.0, 1.0], "", Linear),
        (class, "GravityScale") if class.is_character_controller() => rule([0.0, 2.0], "×", Linear),
        (class, "BodyCamera") if class.is_character_controller() => rule([0.0, 1.0], "", Linear),
        (class, "SprintBuildTime") if class.is_character_controller() => {
            rule([0.0, 5.0], "s", Linear)
        }
        (class, "CoyoteTime" | "JumpBuffer") if class.is_character_controller() => {
            rule([0.0, 1.0], "s", Linear)
        }
        (class, "MaxJumps") if class.is_character_controller() => rule([0.0, 5.0], "", Whole),
        (class, "MaxSlopeAngle") if class.is_character_controller() => {
            rule([0.0, 90.0], "°", Linear)
        }
        (class, "TurnSpeed") if class.is_character_controller() => rule([0.0, 2_000.0], "°/s", Log),
        (class, "GroundFriction") if class.is_character_controller() => {
            rule([0.0, 10.0], "", Linear)
        }
        (class, "PushForce") if class.is_character_controller() => rule([0.0, 100_000.0], "", Log),
        // A mover's caps and how quickly it gets there.
        (
            class,
            "MaxForce" | "MaxTorque" | "MaxVelocity" | "MaxAngularVelocity" | "Responsiveness",
        ) if class.is_mover() => rule([0.0, 1_000_000.0], "", Log),
        // A wheel: its size and spring in lengths, its grip and dust.
        (ClassName::VehicleWheel, "Radius" | "SuspensionRestLength") => ScrubRule {
            length: true,
            ..rule([0.0, 20.0], "", Log)
        },
        (ClassName::VehicleWheel, "SuspensionStiffness" | "SuspensionDamping") => {
            rule([0.0, 1_000.0], "", Log)
        }
        (ClassName::VehicleWheel, "Friction") => rule([0.0, 5.0], "", Linear),
        (ClassName::VehicleWheel, "DustIntensity") => rule([0.0, 3.0], "", Linear),
        // A Clickable's reach.
        (ClassName::ClickDetector, "MaxActivationDistance") => ScrubRule {
            length: true,
            ..rule([0.0, 500.0], "", Log)
        },
        // A Mechanism's swing or slide, its times, and how far open it is.
        (ClassName::Mechanism, "OpenAmount") => rule([-180.0, 180.0], "", Linear),
        (ClassName::Mechanism, "OpenTime" | "AutoCloseDelay") => rule([0.0, 10.0], "s", Log),
        (ClassName::Mechanism, "Openness") => rule([0.0, 1.0], "", Linear),
        // A UI element's text size and stacking.
        (class, "TextSize") if crate::style_panel::is_styled(class) => {
            rule([0.0, 200.0], "px", Log)
        }
        (class, "ZIndex") if crate::style_panel::is_styled(class) => rule([-10.0, 10.0], "", Whole),
        // Counts: coins a pickup gives, a Counter's goal, enemies to beat.
        (ClassName::Pickup, "Amount") => rule([1.0, 100.0], "", Whole),
        (ClassName::Pickup, "RespawnTime") => rule([0.0, 120.0], "s", Log),
        (ClassName::Counter, "GoalNumber") => rule([1.0, 100.0], "", Whole),
        (ClassName::GameResult, "KnockOuts") => rule([0.0, 50.0], "", Whole),
        (ClassName::GameResult, "Lives") => rule([1.0, 20.0], "", Whole),
        (ClassName::GameResult, "Round") => rule([1.0, 100.0], "", Whole),
        // A prompt's hold and reach.
        (ClassName::ProximityPrompt, "HoldDuration") => rule([0.0, 10.0], "s", Log),
        (ClassName::ProximityPrompt, "MaxActivationDistance") => ScrubRule {
            length: true,
            ..rule([0.0, 100.0], "", Log)
        },
        _ => return None,
    })
}

/// Two properties shown as one range row (inspector overhaul): the low
/// end's row draws both, and the high end has none of its own.
#[derive(Clone, Copy, Debug)]
pub(super) struct RangePair {
    pub high: &'static str,
    /// The undo step's name.
    pub label: &'static str,
    pub rule: ScrubRule,
}

/// The range row `class`'s `low` starts, where it starts one.
pub(super) fn range_pair(class: ClassName, low: &str) -> Option<RangePair> {
    use numeric::Scale::{Linear, Log};
    Some(match (class, low) {
        // Both ends of what automatic exposure may do, in stops.
        (ClassName::Lighting, "MinExposure") => RangePair {
            high: "MaxExposure",
            label: "Change EV Range",
            rule: rule([-8.0, 8.0], "EV", Linear),
        },
        // A ClimateSeason's daily low and high, its storms' and dry
        // spells' shortest and longest, and its storms' strength.
        (ClassName::ClimateSeason, "MinTemperature") => RangePair {
            high: "MaxTemperature",
            label: "Change Temperature",
            rule: rule([-30.0, 45.0], "°C", Linear),
        },
        (ClassName::ClimateSeason, "StormMinHours") => RangePair {
            high: "StormMaxHours",
            label: "Change Storm Length",
            rule: rule([0.0, 72.0], "h", Log),
        },
        (ClassName::ClimateSeason, "DrySpellMinHours") => RangePair {
            high: "DrySpellMaxHours",
            label: "Change Dry Spell",
            rule: rule([0.0, 240.0], "h", Log),
        },
        (ClassName::ClimateSeason, "IntensityMin") => RangePair {
            high: "IntensityMax",
            label: "Change Storm Strength",
            rule: rule([0.0, 1.0], "", Linear),
        },
        // Where distance fog begins and where it hides everything.
        // How near the world streams in for sure, and how far it aims to.
        (ClassName::Workspace, "StreamingMinRadius") => RangePair {
            high: "StreamingTargetRadius",
            label: "Change Streaming Radius",
            rule: ScrubRule {
                length: true,
                ..rule([0.0, 100_000.0], "", Log)
            },
        },
        // Where a placed sound starts to fade and where it's silent.
        (ClassName::Sound, "RollOffMinDistance") => RangePair {
            high: "RollOffMaxDistance",
            label: "Change Fade Distance",
            rule: ScrubRule {
                length: true,
                ..rule([0.0, 10_000.0], "", Log)
            },
        },
        // How far a joint may turn or slide each way while its limits are
        // on, a ball socket's twist, and a spring's shortest and longest.
        (ClassName::HingeConstraint | ClassName::CylindricalConstraint, "LowerAngle") => {
            RangePair {
                high: "UpperAngle",
                label: "Change Angle Limits",
                rule: rule([-180.0, 180.0], "°", Linear),
            }
        }
        (ClassName::BallSocketConstraint, "TwistLowerAngle") => RangePair {
            high: "TwistUpperAngle",
            label: "Change Twist Limits",
            rule: rule([-180.0, 180.0], "°", Linear),
        },
        (ClassName::PrismaticConstraint | ClassName::CylindricalConstraint, "LowerLimit") => {
            RangePair {
                high: "UpperLimit",
                label: "Change Slide Limits",
                rule: ScrubRule {
                    length: true,
                    ..rule([-50.0, 50.0], "", Linear)
                },
            }
        }
        (ClassName::SpringConstraint, "MinLength") => RangePair {
            high: "MaxLength",
            label: "Change Length Limits",
            rule: ScrubRule {
                length: true,
                ..rule([0.0, 1_000.0], "", Log)
            },
        },
        // A VehicleSeat's engine speed at rest and at its most.
        (ClassName::VehicleSeat, "IdleRpm") => RangePair {
            high: "RedlineRpm",
            label: "Change Engine Speed",
            rule: rule([0.0, 12_000.0], "rpm", Linear),
        },
        // How near and far a controller's camera zooms.
        (class, "CameraMinZoomDistance") if class.is_character_controller() => RangePair {
            high: "CameraMaxZoomDistance",
            label: "Change Zoom",
            rule: ScrubRule {
                length: true,
                ..rule([0.0, 1_000.0], "", Log)
            },
        },
        (ClassName::Lighting, "FogStart") | (ClassName::FogEffect, "Start") => RangePair {
            high: if class == ClassName::Lighting {
                "FogEnd"
            } else {
                "End"
            },
            label: "Change Fog Distance",
            rule: ScrubRule {
                length: true,
                ..rule([0.0, 100_000.0], "", Log)
            },
        },
        _ => return None,
    })
}

/// Whether `class`'s `name` is the high end of a range row, so it has no
/// row of its own.
pub(super) fn is_range_high(class: ClassName, name: &str) -> bool {
    (class.is_character_controller() && name == "CameraMaxZoomDistance")
        || matches!(
            (class, name),
            (ClassName::Lighting, "MaxExposure" | "FogEnd")
                | (ClassName::FogEffect, "End")
                | (
                    ClassName::ClimateSeason,
                    "MaxTemperature" | "StormMaxHours" | "DrySpellMaxHours" | "IntensityMax"
                )
                | (ClassName::Sound, "RollOffMaxDistance")
                | (ClassName::Workspace, "StreamingTargetRadius")
                | (
                    ClassName::HingeConstraint | ClassName::CylindricalConstraint,
                    "UpperAngle"
                )
                | (ClassName::BallSocketConstraint, "TwistUpperAngle")
                | (
                    ClassName::PrismaticConstraint | ClassName::CylindricalConstraint,
                    "UpperLimit"
                )
                | (ClassName::SpringConstraint, "MaxLength")
                | (ClassName::VehicleSeat, "RedlineRpm")
                | (
                    ClassName::ParticleEmitter,
                    "SizeEnd" | "ColorEnd" | "TransparencyEnd"
                )
        )
}

/// The end value a ParticleEmitter's `start` blends to over each
/// particle's life, drawn beside it on one row (inspector overhaul).
pub(super) fn life_end(class: ClassName, start: &str) -> Option<&'static str> {
    if class != ClassName::ParticleEmitter {
        return None;
    }
    Some(match start {
        "Size" => "SizeEnd",
        "Color" => "ColorEnd",
        "Transparency" => "TransparencyEnd",
        _ => return None,
    })
}

/// A start and end pair's row: the start's box, an arrow, then the end's
/// box, each half the row; the edit for whichever changed.
pub(super) fn life_row(
    ui: &mut egui::Ui,
    class: ClassName,
    names: [&'static str; 2],
    values: [Value; 2],
) -> Option<Edit> {
    let room = numeric::row_room(ui);
    let height = ui.spacing().interact_size.y;
    let each = ((room - LIFE_ARROW - 2.0 * AXIS_GAP) / 2.0)
        .floor()
        .max(MIN_AXIS_WIDTH);
    let mut edit = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = AXIS_GAP;
        for (index, (name, value)) in names.into_iter().zip(values).enumerate() {
            if index == 1 {
                ui.add_sized(
                    [LIFE_ARROW, height],
                    egui::Label::new(egui::RichText::new(crate::theme::icons::ARROW_RIGHT).weak()),
                )
                .tip(tr("At birth, then by the end of each particle's life"));
            }
            ui.allocate_ui_with_layout(
                egui::vec2(each, height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let mut clip = ui.clip_rect();
                    clip.max.x = clip.max.x.min(ui.max_rect().right());
                    ui.set_clip_rect(clip);
                    ui.set_max_width(each);
                    ui.spacing_mut().interact_size.x = each;
                    let made = match value {
                        Value::Number(number) => {
                            let rule = scrub_rule(class, name).unwrap_or(rule(
                                [0.0, 1.0],
                                "",
                                numeric::Scale::Linear,
                            ));
                            scrub_row(ui, name, number, &rule).map(Value::Number)
                        }
                        Value::Color3(color) => {
                            let byte =
                                |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
                            let mut bytes = [color.r, color.g, color.b].map(byte);
                            crate::color_palette::edit_srgb(ui, &mut bytes)
                                .changed()
                                .then(|| {
                                    let [r, g, b] = bytes.map(|channel| f32::from(channel) / 255.0);
                                    Value::Color3(Color3::new(r, g, b))
                                })
                        }
                        _ => None,
                    };
                    if let Some(value) = made {
                        edit = Some(Edit::Property(name, value));
                    }
                },
            );
        }
    });
    edit
}

/// The arrow's width between a start and end pair's boxes.
const LIFE_ARROW: f32 = 12.0;

/// How many units one of the unit lengths are shown in is, and the word
/// a box shows for it ("units", "m", "ft").
fn length_unit() -> (f64, &'static str) {
    axcenity_editor_kit::lengths::unit()
}

/// What's stored for `rule` as the box shows it: a length in the unit
/// chosen for lengths, its range and unit with it.
pub(super) fn shown_as(rule: &ScrubRule) -> (f64, [f64; 2], &'static str) {
    if rule.length {
        let (per, word) = length_unit();
        (per, rule.range.map(|end| end / per), word)
    } else if is_share(rule) {
        (0.01, rule.range.map(|end| end * 100.0), "%")
    } else {
        (rule.per, rule.range.map(|end| end / rule.per), rule.unit)
    }
}

/// A ClimateSeason's Length: game days, or real minutes when its Climate's
/// LengthUnit is RealMinutes.
pub(super) fn season_length(in_minutes: bool) -> ScrubRule {
    let unit = if in_minutes { "min" } else { "days" };
    rule([0.0, 365.0], unit, numeric::Scale::Log)
}

/// `value` as plain muted text in the row's column, its unit after it as
/// a box would show it (a [`groups::is_readout`] row).
pub(super) fn readout(ui: &mut egui::Ui, class: ClassName, name: &str, value: &Value) {
    let text = match value {
        Value::Number(number) => match scrub_rule(class, name) {
            Some(rule) => {
                let (per, [low, high], unit) = shown_as(&rule);
                let text = rule
                    .scale
                    .text((number / per) as f32, [low as f32, high as f32]);
                if unit.is_empty() {
                    text
                } else {
                    format!("{text} {unit}")
                }
            }
            None => numeric::Scale::Linear.text(*number as f32, [0.0, 1.0]),
        },
        Value::Bool(true) => tr("Yes").to_owned(),
        Value::Bool(false) => tr("No").to_owned(),
        Value::EnumItem(item) => axcenity_editor_kit::label_text::humanize(&item.item, ""),
        other => format!("{other:?}"),
    };
    let palette = crate::theme::palette(ui.ctx());
    ui.label(egui::RichText::new(text).color(palette.text_secondary))
        .on_hover_text(tr("Worked out while the game runs; scripts read it."));
}

/// Whether `rule` is a share from 0 to 1 with no unit of its own, shown
/// as 0 to 100 % like a transparency (Paul's 2026-12-24 review: one way to
/// show a ratio across the engine). What's stored stays 0 to 1.
fn is_share(rule: &ScrubRule) -> bool {
    rule.range == [0.0, 1.0]
        && rule.unit.is_empty()
        && !rule.length
        && rule.per == 1.0
        && matches!(rule.scale, numeric::Scale::Linear)
}

/// A number drawn by its [`ScrubRule`]; its new value when changed.
pub(super) fn scrub_row(
    ui: &mut egui::Ui,
    name: &str,
    number: f64,
    rule: &ScrubRule,
) -> Option<f64> {
    let (per, [low, high], unit) = shown_as(rule);
    let mut shown = number / per;
    let spec = numeric::Scrub {
        range: [low as f32, high as f32],
        unit,
        default: None,
        scale: rule.scale,
    };
    numeric::scrub_with(ui, name, &mut shown, &spec)
        .changed()
        .then_some(shown * per)
}

/// A [`RangePair`]'s row, `low` and `high` as stored: the edit setting both
/// when either end moved, as one undo step.
pub(super) fn range_row(
    ui: &mut egui::Ui,
    low_name: &'static str,
    pair: &RangePair,
    low: f64,
    high: f64,
) -> Option<Edit> {
    let (per, [lowest, highest], unit) = shown_as(&pair.rule);
    let (mut low, mut high) = (low / per, high / per);
    numeric::range_scaled(
        ui,
        low_name,
        &mut low,
        &mut high,
        lowest..=highest,
        unit,
        pair.rule.scale,
    )
    .changed()
    .then(|| Edit::Properties {
        label: pair.label,
        values: vec![
            (low_name, Value::Number(low * per)),
            (pair.high, Value::Number(high * per)),
        ],
        whole: false,
    })
}

/// Lighting's fixed Exposure, a brightness multiplier, shown in stops as
/// Compensation is (1 is 0 EV, 2 is +1 EV).
pub(super) fn fixed_exposure(ui: &mut egui::Ui, multiplier: f64) -> Option<f64> {
    let mut stops = multiplier.max(1.0e-6).log2();
    numeric::slider(ui, "Exposure", &mut stops, -8.0..=8.0, "EV")
        .changed()
        .then(|| 2f64.powf(stops))
}

/// Draws the control for a property's value and returns its new value if
/// the user changed it this frame.
pub(super) fn value_edit(ui: &mut egui::Ui, name: &str, value: Value) -> Option<Value> {
    edit(ui, name, value, false)
}

/// [`value_edit`] for a length ([`super::lengths::is_length`]): its number
/// boxes show the unit chosen for lengths.
pub(super) fn length_edit(ui: &mut egui::Ui, name: &str, value: Value) -> Option<Value> {
    edit(ui, name, value, true)
}

fn edit(ui: &mut egui::Ui, name: &str, value: Value, length: bool) -> Option<Value> {
    // The box a number or a vector's axis goes in.
    let number_box = if length { length_box } else { math_box };
    match value {
        // A switch, in the accent colour while on (inspector overhaul).
        Value::Bool(mut on) => crate::widgets::toggle(ui, &mut on)
            .changed()
            .then_some(Value::Bool(on)),
        // A slider shows where between crisp and soft the shadows are.
        Value::Number(mut number) if name == "ShadowSoftness" => {
            numeric::slider(ui, name, &mut number, 0.0..=1.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        // Automatic exposure's controls, in stops of brightness.
        Value::Number(mut number) if name == "ExposureCompensation" => {
            numeric::slider(ui, name, &mut number, -4.0..=4.0, "EV")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "MinExposure" => {
            numeric::slider(ui, name, &mut number, -8.0..=0.0, " stops")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "MaxExposure" => {
            numeric::slider(ui, name, &mut number, 0.0..=8.0, " stops")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "ExposureAdaptationSpeed" => {
            numeric::slider(ui, name, &mut number, 0.1..=10.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "ExposureBrightenSpeed" => {
            numeric::slider(ui, name, &mut number, 0.0..=10.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "ExposureDarkKeep" || name == "LocalExposure" => {
            numeric::slider(ui, name, &mut number, 0.0..=1.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "AmbientOcclusionIntensity" => {
            numeric::slider(ui, name, &mut number, 0.0..=2.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        // Lighting's time of day, through the day (the world wraps a
        // value past 24 typed in a script).
        Value::Number(mut number) if name == "ClockTime" => {
            numeric::slider(ui, name, &mut number, 0.0..=24.0, "h")
                .changed()
                .then_some(Value::Number(number))
        }
        // `Edits`, not `Always`: `Always` writes the value back every frame,
        // rounded to one decimal, so just showing it was an undo step.
        Value::Number(mut number) if name == "GeographicLatitude" => {
            numeric::slider(ui, name, &mut number, -90.0..=90.0, "°")
                .changed()
                .then_some(Value::Number(number))
        }
        // The sun's declination: the solstices are about ±23.4°.
        Value::Number(mut number) if name == "SunDeclination" => {
            numeric::slider(ui, name, &mut number, -23.44..=23.44, "°")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "GeographicLongitude" => {
            numeric::slider(ui, name, &mut number, -180.0..=180.0, "°")
                .changed()
                .then_some(Value::Number(number))
        }
        // Hours ahead of UTC: whole, half and quarter hours are all in use,
        // so a drag goes by quarter hours.
        Value::Number(mut number) if name == "TimeZone" => {
            let was = number;
            numeric::slider(ui, name, &mut number, -12.0..=14.0, "h UTC");
            let number = (number * 4.0).round() / 4.0;
            (number != was).then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "NorthOffset" => {
            numeric::slider(ui, name, &mut number, 0.0..=360.0, "°")
                .changed()
                .then_some(Value::Number(number))
        }
        // Lighting's date, scrubbed through the year by its day (typed as
        // YYYY-MM-DD or a day number), keeping its year.
        Value::String(text) if name == "Date" => date_row(ui, &text).map(Value::String),
        // Which way Clouds drift (a SpotLight's or emitter's Direction is a
        // Vector3).
        Value::Number(mut number) if name == "Direction" => {
            numeric::slider(ui, name, &mut number, 0.0..=360.0, "°")
                .changed()
                .then_some(Value::Number(number))
        }
        // An Atmosphere's air, Clouds' cover and thickness, and the
        // Weather's shares.
        Value::Number(mut number)
            if matches!(
                name,
                "Density"
                    | "Offset"
                    | "Cover"
                    | "Intensity"
                    | "Wetness"
                    | "SnowCover"
                    | "SnowSlowdown"
                    | "SnowSpeedScale"
            ) =>
        {
            numeric::slider(ui, name, &mut number, 0.0..=1.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "SnowThickness" => {
            numeric::slider(ui, name, &mut number, 0.0..=2.0, " units")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if name == "SunsetWarmth" => {
            numeric::slider(ui, name, &mut number, 0.0..=2.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        Value::Number(mut number) if matches!(name, "Glare" | "Haze" | "AerialPerspective") => {
            numeric::slider(ui, name, &mut number, 0.0..=10.0, "")
                .changed()
                .then_some(Value::Number(number))
        }
        // A UI element's three see-through parts, as percentages.
        Value::Number(number) if is_ui_transparency(name) => {
            transparency_slider(ui, name, number).map(Value::Number)
        }
        // A texture's turn: typed, or one of the common angles.
        Value::Number(mut number) if name == "TextureRotation" => {
            crate::texture_turn::turn_control(ui, &mut number).then_some(Value::Number(number))
        }
        // A UI element's or a particle's turn, in degrees clockwise.
        Value::Number(mut number) if name == "Rotation" => {
            let current = number;
            let drag = egui::DragValue::new(&mut number)
                .speed(1.0)
                .suffix("°")
                .max_decimals(1);
            math_box(ui, 0, drag, current).then_some(Value::Number(number))
        }
        // Limited at both ends: a scrub box (by orders of size over a wide
        // range from 0, such as a design width of 1 to 10,000).
        Value::Number(number)
            if !length
                && let Some((_, range)) = number_limits(name)
                && range.end().is_finite() =>
        {
            let (low, high) = (*range.start(), *range.end());
            let scale = if low >= 0.0 && high - low > 100.0 {
                numeric::Scale::Log
            } else {
                numeric::Scale::Linear
            };
            // A share (0 to 1, or a weather sound's 0 to 4 times as built)
            // as a percentage, as every other ratio is shown.
            let rule = ScrubRule {
                range: [low, high],
                ..rule([0.0, 1.0], "", scale)
            };
            let per = if is_share(&rule) || is_weather_volume(name) {
                0.01
            } else {
                1.0
            };
            let mut shown = number / per;
            let spec = numeric::Scrub {
                range: [(low / per) as f32, (high / per) as f32],
                unit: if per == 1.0 { "" } else { "%" },
                default: None,
                scale,
            };
            numeric::scrub_with(ui, name, &mut shown, &spec)
                .changed()
                .then_some(Value::Number(shown * per))
        }
        Value::Number(mut number) => {
            let current = number;
            let mut drag = egui::DragValue::new(&mut number).max_decimals(MAX_DECIMALS);
            drag = match number_limits(name) {
                Some((speed, range)) => drag.speed(speed).range(range),
                None => drag.speed(0.1),
            };
            // `clamp_existing_to_range(false)`: only clamp what the user
            // types or drags, never a value that was already there, so just
            // selecting a part can't change it.
            let drag = drag.clamp_existing_to_range(false);
            // As wide as the column, so every box ends on one line.
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.x = numeric::row_room(ui);
                number_box(ui, 0, drag, current)
            })
            .inner
            .then_some(Value::Number(number))
        }
        // Shown but not typed into: each half-typed path would be loaded
        // (and fail). Importing a model sets it.
        Value::String(text) if name == "ScreenInsets" => {
            let current = if text.eq_ignore_ascii_case("DeviceSafeInsets") {
                "DeviceSafeInsets"
            } else {
                "None"
            };
            choice_control(ui, name, current, &["None", "DeviceSafeInsets"], |insets| {
                insets
            })
            .map(|insets| Value::String(insets.to_owned()))
        }
        // A UI kit theme: typed (a project's own) or picked from the presets.
        Value::String(text) if name == "Theme" => theme_control(ui, text).map(Value::String),
        Value::String(text) if name == "ScaleMode" => {
            let current = ["Fit", "Scale"]
                .into_iter()
                .find(|mode| text.eq_ignore_ascii_case(mode))
                .unwrap_or("Fixed");
            choice_control(ui, name, current, &["Fixed", "Fit", "Scale"], |mode| mode)
                .map(|mode| Value::String(mode.to_owned()))
        }
        // A character controller's movement preset (AP2e): the built-in
        // ones and Custom; picking one writes its values.
        Value::String(text) if name == "MovementPreset" => {
            let choices: Vec<&'static str> = axcenity_core::movement_preset::MOVEMENT_PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain([axcenity_core::movement_preset::CUSTOM])
                .collect();
            let current = choices
                .iter()
                .copied()
                .find(|choice| text.eq_ignore_ascii_case(choice))
                .unwrap_or(axcenity_core::movement_preset::CUSTOM);
            choice_control(ui, name, current, &choices, |choice| choice)
                .map(|choice| Value::String(choice.to_owned()))
        }
        // A VehicleSeat's driving preset: the built-in ones and Custom;
        // picking one writes its values.
        Value::String(text) if name == "VehiclePreset" => {
            let choices: Vec<&'static str> = axcenity_core::vehicle_preset::VEHICLE_PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain([axcenity_core::movement_preset::CUSTOM])
                .collect();
            let current = choices
                .iter()
                .copied()
                .find(|choice| text.eq_ignore_ascii_case(choice))
                .unwrap_or(axcenity_core::movement_preset::CUSTOM);
            choice_control(ui, name, current, &choices, |choice| choice)
                .map(|choice| Value::String(choice.to_owned()))
        }
        // How a character controller finds walls (AP2c).
        Value::String(text) if name == "CollisionMode" => {
            let current = if text.eq_ignore_ascii_case("Sweep") {
                "Sweep"
            } else {
                "Rays"
            };
            choice_control(ui, name, current, &["Rays", "Sweep"], |mode| mode)
                .map(|mode| Value::String(mode.to_owned()))
        }
        // How a Cloth's top edge is held.
        Value::String(text) if name == "Pinned" => {
            let current = if text.eq_ignore_ascii_case("Corners") {
                "Corners"
            } else {
                "Edge"
            };
            choice_control(
                ui,
                name,
                current,
                &["Edge", "Corners"],
                |pinned| match pinned {
                    "Corners" => tr("At its two top corners"),
                    _ => tr("All along its top edge"),
                },
            )
            .map(|pinned| Value::String(pinned.to_owned()))
        }
        // How a Rope's LinkMesh is laid along it.
        Value::String(text) if name == "LinkStyle" => {
            let current = if text.eq_ignore_ascii_case("Bend") {
                "Bend"
            } else {
                "Links"
            };
            choice_control(ui, name, current, &["Links", "Bend"], |style| match style {
                "Bend" => tr("Bend, like a cable"),
                _ => tr("Links, like a chain"),
            })
            .map(|style| Value::String(style.to_owned()))
        }
        // A ScrollingFrame's axes.
        Value::String(text) if name == "ScrollingDirection" || name == "AutomaticCanvasSize" => {
            // What the layout makes of anything else.
            let (choices, otherwise): (&[&'static str], _) = if name == "ScrollingDirection" {
                (&["X", "Y", "XY"], "XY")
            } else {
                (&["None", "X", "Y", "XY"], "None")
            };
            let current = choices
                .iter()
                .copied()
                .find(|choice| text.eq_ignore_ascii_case(choice))
                .unwrap_or(otherwise);
            choice_control(ui, name, current, choices, |choice| choice)
                .map(|choice| Value::String(choice.to_owned()))
        }
        // An IKControl's Type.
        Value::String(text) if name == "Type" => {
            let choices: &[&'static str] = &["Transform", "Position", "Rotation", "LookAt"];
            let current = choices
                .iter()
                .copied()
                .find(|choice| text.eq_ignore_ascii_case(choice))
                .unwrap_or("Position");
            choice_control(ui, name, current, choices, |choice| choice)
                .map(|choice| Value::String(choice.to_owned()))
        }
        // A Slider's or ProgressBar's way, a ProgressBar's shape and a Toggle's look.
        Value::String(text) if matches!(name, "Orientation" | "Style" | "Shape") => {
            let choices: &[&'static str] = match name {
                "Orientation" => &["Horizontal", "Vertical"],
                "Shape" => &["Bar", "Ring"],
                _ => &["Switch", "Checkbox"],
            };
            // What the layout makes of anything else: the first.
            let current = choices
                .iter()
                .copied()
                .find(|choice| text.eq_ignore_ascii_case(choice))
                .unwrap_or(choices[0]);
            choice_control(ui, name, current, choices, |choice| choice)
                .map(|choice| Value::String(choice.to_owned()))
        }
        // A Dropdown's choices, one per line.
        Value::String(mut text) if name == "Options" => ui
            .add(egui::TextEdit::multiline(&mut text).desired_rows(3))
            .changed()
            .then_some(Value::String(text)),
        Value::String(mut text) if name == "MeshId" => {
            ui.add_enabled(false, egui::TextEdit::singleline(&mut text))
                .on_disabled_hover_text(tr(
                    "The model's file in the project. Import Model (in the toolbar or \
                     the File menu) sets it; to use another model, import that one.",
                ));
            None
        }
        Value::String(mut text) => ui
            .text_edit_singleline(&mut text)
            .changed()
            .then_some(Value::String(text)),
        Value::Vector3(mut vector) => {
            let (speed, min) = match name {
                // Degrees, so a bigger step per point dragged.
                "Orientation" => (1.0, f32::NEG_INFINITY),
                "Size" => (0.1, MIN_SIZE),
                _ => (0.1, f32::NEG_INFINITY),
            };
            let mut changed = false;
            axis_columns(ui, 3, |ui, index| {
                let (axis, number) = match index {
                    0 => ("X ", &mut vector.x),
                    1 => ("Y ", &mut vector.y),
                    _ => ("Z ", &mut vector.z),
                };
                let current = f64::from(*number);
                let drag = egui::DragValue::new(number)
                    .prefix(axis)
                    .speed(speed)
                    .range(min..=f32::INFINITY)
                    .clamp_existing_to_range(false)
                    .max_decimals(MAX_DECIMALS);
                // `|=` keeps `changed` true once any axis changes.
                changed |= number_box(ui, index, drag, current);
            });
            changed.then_some(Value::Vector3(vector))
        }
        Value::Vector2(mut vector) => {
            let mut changed = false;
            // A SurfaceAppearance's are in copies of a texture, not pixels.
            let speed = if matches!(name, "Tiling" | "Offset") {
                0.01
            } else {
                1.0
            };
            axis_columns(ui, 2, |ui, index| {
                let (axis, number) = if index == 0 {
                    ("X ", &mut vector.x)
                } else {
                    ("Y ", &mut vector.y)
                };
                let current = f64::from(*number);
                let drag = egui::DragValue::new(number)
                    .prefix(axis)
                    .speed(speed)
                    .max_decimals(MAX_DECIMALS);
                changed |= number_box(ui, index, drag, current);
            });
            changed.then_some(Value::Vector2(vector))
        }
        Value::UDim2(mut value) => {
            // Two columns, Scale (a share of the parent's size) and Offset
            // (pixels added), named over them, and a row each for X and Y
            // (Paul 2026-12-24: "S" and "O" alone didn't say what they are).
            let mut changed = false;
            let palette = crate::theme::palette(ui.ctx());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                axis_columns(ui, 2, |ui, index| {
                    let (word, tip) = if index == 0 {
                        (
                            tr("Scale"),
                            tr("A share of the parent's size: 1 is all of it."),
                        )
                    } else {
                        (tr("Offset"), tr("Pixels added after the scale."))
                    };
                    ui.label(egui::RichText::new(word).small().color(palette.text_weak))
                        .on_hover_text(tip);
                });
                for (axis, component) in [("X ", &mut value.x), ("Y ", &mut value.y)] {
                    axis_columns(ui, 2, |ui, index| {
                        let drag = if index == 0 {
                            egui::DragValue::new(&mut component.scale)
                                .prefix(axis)
                                .speed(0.01)
                                .custom_formatter(|v, _| numeric::trimmed(format!("{v:.3}")))
                        } else {
                            egui::DragValue::new(&mut component.offset)
                                .prefix(axis)
                                .suffix(" px")
                                .speed(1.0)
                                .max_decimals(MAX_DECIMALS)
                        };
                        changed |= ui.add(drag).changed();
                    });
                }
            });
            changed.then_some(Value::UDim2(value))
        }
        Value::Color3(color) => color_control(ui, color).map(Value::Color3),
        Value::PartType(shape) => {
            choice_control(ui, name, shape, &PartType::ALL, |s| s.as_str()).map(Value::PartType)
        }
        Value::Material(material) => {
            choice_control(ui, name, material, &Material::ALL, |m| m.as_str()).map(Value::Material)
        }
        Value::ParticleType(kind) => {
            choice_control(ui, name, kind, &ParticleType::ALL, |k| k.as_str())
                .map(Value::ParticleType)
        }
        Value::TextureChannel(channel) => {
            choice_control(ui, name, channel, &TextureChannel::ALL, |c| c.as_str())
                .map(Value::TextureChannel)
        }
        Value::ToneMapping(curve) => {
            choice_control(ui, name, curve, &ToneMapping::ALL, |c| c.as_str())
                .map(Value::ToneMapping)
        }
        Value::CFrame(cf) => cframe_control(ui, cf).map(Value::CFrame),
        Value::EnumItem(item) => enum_item_control(ui, name, &item).map(Value::EnumItem),
        // Edited with the world at hand (`object_control`), and with the
        // part's material at hand (`physical_control`).
        Value::Instance(_) | Value::PhysicalProperties(_) => None,
        Value::NumberSequence(sequence) => {
            super::curves::number_sequence_control(ui, name, &sequence).map(Value::NumberSequence)
        }
        Value::ColorSequence(sequence) => {
            super::curves::color_sequence_control(ui, &sequence).map(Value::ColorSequence)
        }
    }
}

/// A part's `CustomPhysicalProperties`: a Custom box and its five numbers.
/// Off, the numbers are the material's, greyed out; turning it on starts
/// from them. Returns the new value (`None` for the material's).
pub(super) fn physical_control(
    ui: &mut egui::Ui,
    instance: &Instance,
    custom: Option<PhysicalProperties>,
) -> Option<Option<PhysicalProperties>> {
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    let mut on = custom.is_some();
    let mut numbers = custom.unwrap_or_else(|| material.physical()).to_array();
    let mut changed = None;
    let mut dragged = false;
    // In `PhysicalProperties.new`'s order: name, range, hover text.
    let rows: [(&str, f32, f32, &str); 5] = [
        (
            "Density ",
            PhysicalProperties::MIN_DENSITY,
            100.0,
            "Mass per cubic unit.",
        ),
        ("Friction ", 0.0, 2.0, "0 slides like ice; 2 grips."),
        (
            "Elasticity ",
            0.0,
            1.0,
            "How much speed a bounce keeps: 0 none, 1 all.",
        ),
        (
            "Friction weight ",
            0.0,
            100.0,
            "Where two parts touch, the one with the bigger weight decides more of the friction.",
        ),
        (
            "Elasticity weight ",
            0.0,
            100.0,
            "Where two parts touch, the one with the bigger weight decides more of the bounce.",
        ),
    ];
    ui.vertical(|ui| {
        let hint = format!(
            "Off, it weighs, grips and bounces like {}. On, these numbers are its own.",
            material.as_str()
        );
        if ui
            .checkbox(&mut on, tr("Custom"))
            .on_hover_text(hint)
            .changed()
        {
            changed = Some(on.then(|| material.physical()));
        }
        ui.add_enabled_ui(on, |ui| {
            for (number, (label, min, max, hint)) in numbers.iter_mut().zip(rows) {
                let drag = egui::DragValue::new(number)
                    .prefix(label)
                    .speed(0.01)
                    .range(min..=max)
                    .max_decimals(MAX_DECIMALS);
                dragged |= ui.add(drag).on_hover_text(hint).changed();
            }
        });
    });
    if dragged {
        changed = Some(Some(PhysicalProperties::from_array(numbers)));
    }
    changed
}

/// A CFrame as its position and its rotation in degrees (as a part's
/// Orientation). The rotation is only rewritten when it's edited.
pub(super) fn cframe_control(ui: &mut egui::Ui, cf: CFrame) -> Option<CFrame> {
    use axcenity_render::glam::Quat;
    let [x, y, z, w] = cf.rotation;
    let rotation = Quat::from_xyzw(x, y, z, w);
    let orientation = axcenity_scene::orientation_from_rotation(rotation);
    let (position, turned) = ui
        .vertical(|ui| {
            (
                length_edit(ui, "Position", Value::Vector3(cf.position)),
                value_edit(ui, "Orientation", Value::Vector3(orientation)),
            )
        })
        .inner;
    let mut changed = None;
    if let Some(Value::Vector3(position)) = position {
        changed = Some(CFrame { position, ..cf });
    }
    if let Some(Value::Vector3(orientation)) = turned {
        let rotation = axcenity_scene::rotation_from_orientation(orientation);
        changed = Some(CFrame {
            rotation: rotation.to_array(),
            ..changed.unwrap_or(cf)
        });
    }
    changed
}

/// The items of `enum_name`, when it's one of the enums properties use.
pub(crate) fn enum_items(enum_name: &str) -> Option<Vec<&'static str>> {
    Some(match enum_name {
        "Material" => Material::ALL.iter().map(|m| m.as_str()).collect(),
        "PartType" => PartType::ALL.iter().map(|t| t.as_str()).collect(),
        "TextureChannel" => TextureChannel::ALL.iter().map(|c| c.as_str()).collect(),
        "ParticleType" => ParticleType::ALL.iter().map(|t| t.as_str()).collect(),
        "ToneMapping" => ToneMapping::ALL.iter().map(|t| t.as_str()).collect(),
        // The enums properties hold: core's registry (roadmap R25).
        name => axcenity_core::schema::enum_items(name)?.to_vec(),
    })
}

/// An enum item: a dropdown of the items when it's one of the enums
/// properties use, else its name, shown.
pub(super) fn enum_item_control(
    ui: &mut egui::Ui,
    name: &str,
    item: &EnumItem,
) -> Option<EnumItem> {
    let Some(names) = enum_items(&item.enum_name) else {
        ui.label(format!("{}.{}", item.enum_name, item.item));
        return None;
    };
    let current = names
        .iter()
        .copied()
        .find(|n| *n == item.item)
        .unwrap_or(names[0]);
    choice_control(ui, name, current, &names, item_words).map(|picked| EnumItem {
        enum_name: item.enum_name.clone(),
        item: picked.to_owned(),
    })
}

/// Plain words for an enum item whose code name doesn't read as a choice
/// (a door's `Opens`: the game jobs walk, 2026-12-30); others show as
/// they're named.
fn item_words(item: &'static str) -> &'static str {
    match item {
        "WhenUsed" => tr(tr_key("When you press E")),
        "WhenNear" => tr(tr_key("When you walk up")),
        "AllOfThem" => tr(tr_key("All of them")),
        "Number" => tr(tr_key("A number")),
        "ShowMessage" => tr(tr_key("Show a message")),
        "KnockOutEnemies" => tr(tr_key("You knock out the enemies")),
        "CounterGoal" => tr(tr_key("The Counter reaches its goal")),
        "TouchPart" => tr(tr_key("You touch a part")),
        "HealthRunsOut" => tr(tr_key("Your health runs out")),
        "Falls" => tr(tr_key("You fall")),
        "LivesRunOut" => tr(tr_key("You run out of lives")),
        other => other,
    }
}

/// A color swatch that opens the preset swatches, the saved palettes and a
/// color picker, with the 0–255 values beside it.
pub(crate) fn color_control(ui: &mut egui::Ui, color: Color3) -> Option<Color3> {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut bytes = [color.r, color.g, color.b].map(byte);
    let mut picked = None;
    ui.horizontal(|ui| {
        if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
            let [r, g, b] = bytes.map(|channel| f32::from(channel) / 255.0);
            picked = Some(Color3::new(r, g, b));
        }
        let shown = picked.unwrap_or(color);
        ui.weak(format!(
            "{}, {}, {}",
            byte(shown.r),
            byte(shown.g),
            byte(shown.b)
        ));
    });
    picked
}

/// A dropdown to pick one item of an enum such as `Material`.
/// A UI container's `Theme`: a box to type a project's own theme in, and a
/// menu of the UI kit's presets (each with what it's like).
/// Lighting's `Date`: a slider through the days of its year (shown as the
/// date), which also takes a typed `YYYY-MM-DD` or day number. A date that
/// doesn't read starts from the default one.
fn date_row(ui: &mut egui::Ui, text: &str) -> Option<String> {
    use axcenity_core::sun::{CalendarDate, DEFAULT_DATE};
    let date = CalendarDate::parse(text)
        .or_else(|| CalendarDate::parse(DEFAULT_DATE))
        .expect("the default date reads");
    let year = date.year;
    let last = CalendarDate {
        month: 12,
        day: 31,
        year,
    }
    .day_of_year();
    let mut day = f64::from(date.day_of_year());
    // A whole date typed may be in another year, which the slider can't hold.
    let typed_date = std::cell::Cell::new(None);
    // The slider and its date fit the column, as the scrub boxes do.
    ui.spacing_mut().slider_width = (numeric::row_room(ui) - 96.0).max(40.0);
    let changed = ui
        .add(
            egui::Slider::new(&mut day, 1.0..=f64::from(last))
                .step_by(1.0)
                .custom_formatter(move |day, _| {
                    CalendarDate::from_day_of_year(year, day as u32).to_string()
                })
                .custom_parser(|typed| match CalendarDate::parse(typed) {
                    Some(whole) => {
                        typed_date.set(Some(whole));
                        Some(f64::from(whole.day_of_year()))
                    }
                    None => typed.trim().parse::<f64>().ok(),
                }),
        )
        .on_hover_text(tr(
            "The day the sun is worked out for when Sun Mode is Geographic. Drag through the \
             year, or type a date such as 2026-06-21.",
        ))
        .changed();
    let picked = typed_date.get().unwrap_or_else(|| {
        CalendarDate::from_day_of_year(year, day.round().clamp(1.0, 366.0) as u32)
    });
    (changed && picked != date).then(|| picked.to_string())
}

fn theme_control(ui: &mut egui::Ui, mut text: String) -> Option<String> {
    let mut changed = None;
    ui.horizontal(|ui| {
        let typed = ui.add(
            egui::TextEdit::singleline(&mut text)
                .hint_text(tr("None"))
                .desired_width(110.0),
        );
        if typed.changed() {
            changed = Some(text.clone());
        }
        ui.menu_button(crate::theme::icons::CARET_DOWN, |ui| {
            if ui.button(tr("None")).clicked() {
                changed = Some(String::new());
                ui.close();
            }
            for theme in axcenity_ui::kit::THEMES {
                let button = ui.selectable_label(text.eq_ignore_ascii_case(theme.name), theme.name);
                if button.on_hover_text(theme.about).clicked() {
                    changed = Some(theme.name.to_owned());
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tr("UI kit themes"));
    });
    changed
}

pub(super) fn choice_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    name: &str,
    current: T,
    items: &[T],
    label: fn(T) -> &'static str,
) -> Option<T> {
    let mut chosen = current;
    // As wide as the column, so every control ends on one line.
    let width = numeric::row_room(ui) - ui.spacing().icon_width;
    egui::ComboBox::from_id_salt(name)
        .width(width)
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for &item in items {
                ui.selectable_value(&mut chosen, item, label(item));
            }
        });
    (chosen != current).then_some(chosen)
}
