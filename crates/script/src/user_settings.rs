//! `game:GetService("UserGameSettings")`: the player's graphics settings,
//! for LocalScripts (such as a settings menu). They belong to the player's
//! computer, not to the game: the player saves them in its `graphics.json`,
//! and the editor's Play starts from the editor's own Graphics settings.
//! `MasterVolume` (Phase 52) is the exception: it's the world's
//! ([`World::master_volume`](axcenity_core::World::master_volume)), kept
//! in save slots. So are `MouseSensitivity`, `GamepadLookSensitivity`,
//! `InvertLook` and `CameraMotion`: SaveService settings (`Look/…`) beside
//! the rebinds, which the input map hands the built-in controllers.
//!
//! `GraphicsQuality` picks a preset, and each other property overrides one
//! of the preset's values, as in the editor's Settings window. Reading one
//! gives the value chosen (its override, or else the preset's), and setting
//! one to nil removes its override. The host hands the settings in with
//! [`ScriptRuntime::set_graphics`](crate::ScriptRuntime::set_graphics) and
//! takes a script's change with `take_graphics_change`.

use axcenity_core::Value;
use axcenity_core::input::{
    CAMERA_MOTION_SETTING, GAMEPAD_LOOK_SENSITIVITY_SETTING, INVERT_LOOK_SETTING, LookSettings,
    MOUSE_SENSITIVITY_SETTING, clamp_sensitivity,
};
use axcenity_render_types::{
    AmbientOcclusion, AntiAliasing, Capabilities, CloudQuality, DepthOfFieldQuality,
    DynamicResolution, GraphicsSettings, GrassDetail, MotionBlurQuality, Quality,
    RAY_TRACING_DISTANCE_RANGE, RENDER_SCALE_RANGE, RayShadowResolution, RayTracedAmbientOcclusion,
    RayTracedGlobalIllumination, RayTracedReflections, RayTracedShadows, ReflectionQuality,
    ShadowQuality, TEXTURE_BUDGET_RANGE, TextureQuality, UPSCALE_SHARPNESS_RANGE, Upscaler,
    UpscalingMode,
};
use mlua::{FromLua, Lua, MetaMethod, UserData, UserDataFields, UserDataMethods};

use crate::instance::{world, world_mut};
use crate::save;
use crate::types::{EnumType, LuaEnumItem, type_name};

/// The graphics settings LocalScripts see and change, kept in the client
/// interpreter's app data.
#[derive(Default)]
pub struct UserGraphics {
    pub settings: GraphicsSettings,
    /// What the GPU can do, which picks Automatic's quality.
    pub capabilities: Capabilities,
    /// True once a script has changed the settings since the host last
    /// took them.
    pub changed: bool,
}

/// How the game's window shows (`UserGameSettings.DisplayMode`): the
/// player's choice for its machine, which hosts with a window of their own
/// apply and keep (the player saves it in `display.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    /// A window with a title bar.
    #[default]
    Windowed,
    /// The whole screen, the display's own mode where the system allows it.
    Fullscreen,
    /// A borderless window that fills the screen, so switching away is
    /// instant.
    Borderless,
}

impl DisplayMode {
    pub const ALL: [DisplayMode; 3] = [
        DisplayMode::Windowed,
        DisplayMode::Fullscreen,
        DisplayMode::Borderless,
    ];

    /// Its item name in `Enum.DisplayMode`.
    pub fn name(self) -> &'static str {
        match self {
            DisplayMode::Windowed => "Windowed",
            DisplayMode::Fullscreen => "Fullscreen",
            DisplayMode::Borderless => "Borderless",
        }
    }

    /// The mode named `name` (as [`DisplayMode::name`] writes it).
    pub fn from_name(name: &str) -> Option<DisplayMode> {
        DisplayMode::ALL
            .into_iter()
            .find(|mode| mode.name() == name)
    }
}

/// The display mode LocalScripts see and change, kept in the client
/// interpreter's app data. `supported` is false where the host has no
/// window of its own to change (the editor's Play in the Scene View).
#[derive(Default)]
pub struct UserDisplay {
    pub mode: DisplayMode,
    pub supported: bool,
    /// True once a script has changed the mode since the host last took it.
    pub changed: bool,
}

pub(crate) fn display_mode_names() -> Vec<&'static str> {
    DisplayMode::ALL.map(DisplayMode::name).to_vec()
}

/// `Enum.GraphicsQuality`'s first item: the quality that suits the machine.
const AUTOMATIC: &str = "Automatic";

/// `Enum.GraphicsQuality`'s items: Automatic, then the presets.
pub(crate) fn quality_names() -> Vec<&'static str> {
    std::iter::once(AUTOMATIC)
        .chain(Quality::ALL.map(Quality::label))
        .collect()
}

pub(crate) fn shadow_quality_names() -> Vec<&'static str> {
    ShadowQuality::ALL.map(ShadowQuality::label).to_vec()
}

pub(crate) fn texture_quality_names() -> Vec<&'static str> {
    TextureQuality::ALL.map(TextureQuality::label).to_vec()
}

pub(crate) fn anti_aliasing_names() -> Vec<&'static str> {
    AntiAliasing::ALL.map(anti_aliasing_name).to_vec()
}

pub(crate) fn ambient_occlusion_names() -> Vec<&'static str> {
    AmbientOcclusion::ALL.map(AmbientOcclusion::label).to_vec()
}

pub(crate) fn reflection_quality_names() -> Vec<&'static str> {
    ReflectionQuality::ALL
        .map(ReflectionQuality::label)
        .to_vec()
}

pub(crate) fn cloud_quality_names() -> Vec<&'static str> {
    CloudQuality::ALL.map(CloudQuality::label).to_vec()
}

pub(crate) fn grass_detail_names() -> Vec<&'static str> {
    GrassDetail::ALL.map(GrassDetail::label).to_vec()
}

pub(crate) fn depth_of_field_quality_names() -> Vec<&'static str> {
    DepthOfFieldQuality::ALL
        .map(DepthOfFieldQuality::label)
        .to_vec()
}

pub(crate) fn motion_blur_quality_names() -> Vec<&'static str> {
    MotionBlurQuality::ALL
        .map(MotionBlurQuality::label)
        .to_vec()
}

pub(crate) fn upscaler_names() -> Vec<&'static str> {
    Upscaler::ALL.map(Upscaler::script_name).to_vec()
}

pub(crate) fn upscaling_mode_names() -> Vec<&'static str> {
    UpscalingMode::ALL.map(UpscalingMode::script_name).to_vec()
}

pub(crate) fn ray_traced_shadows_names() -> Vec<&'static str> {
    RayTracedShadows::ALL.map(RayTracedShadows::label).to_vec()
}

pub(crate) fn ray_traced_ambient_occlusion_names() -> Vec<&'static str> {
    RayTracedAmbientOcclusion::ALL
        .map(RayTracedAmbientOcclusion::label)
        .to_vec()
}

pub(crate) fn ray_traced_global_illumination_names() -> Vec<&'static str> {
    RayTracedGlobalIllumination::ALL
        .map(RayTracedGlobalIllumination::label)
        .to_vec()
}

pub(crate) fn ray_traced_shadow_resolution_names() -> Vec<&'static str> {
    RayShadowResolution::ALL
        .map(RayShadowResolution::label)
        .to_vec()
}

pub(crate) fn ray_traced_reflections_names() -> Vec<&'static str> {
    RayTracedReflections::ALL
        .map(RayTracedReflections::label)
        .to_vec()
}

/// `mode`'s item name in `Enum.AntiAliasing`. Its label ("MSAA 4×") isn't a
/// Lua name.
fn anti_aliasing_name(mode: AntiAliasing) -> &'static str {
    match mode {
        AntiAliasing::Off => "Off",
        AntiAliasing::Fxaa => "FXAA",
        AntiAliasing::Msaa2 => "MSAA2",
        AntiAliasing::Msaa4 => "MSAA4",
        AntiAliasing::Taa => "TAA",
    }
}

/// The player's look settings, from the SaveService settings.
fn look_settings(lua: &Lua) -> mlua::Result<LookSettings> {
    let saves = save::saves(lua)?;
    let saves = saves.borrow();
    Ok(LookSettings::from_settings(
        saves
            .settings
            .iter()
            .map(|(name, value)| (name.as_str(), value)),
    ))
}

/// Keeps a look setting (or, for `None`, goes back to the usual).
fn set_look_setting(lua: &Lua, setting: &str, value: Option<Value>) -> mlua::Result<()> {
    let saves = save::saves(lua)?;
    let mut saves = saves.borrow_mut();
    match value {
        Some(value) => saves.settings.insert(setting.to_owned(), value),
        None => saves.settings.remove(setting),
    };
    Ok(())
}

/// `UserGameSettings`, as LocalScripts see it. Holds nothing itself: the
/// settings are the [`UserGraphics`] in app data.
#[derive(Clone, Copy)]
pub struct LuaUserGameSettings;

fn settings(lua: &Lua) -> GraphicsSettings {
    lua.app_data_ref::<UserGraphics>()
        .map(|graphics| graphics.settings.clone())
        .unwrap_or_default()
}

/// What the GPU can do, as the host last said.
fn capabilities(lua: &Lua) -> Capabilities {
    lua.app_data_ref::<UserGraphics>()
        .map(|graphics| graphics.capabilities)
        .unwrap_or_default()
}

/// Changes the settings with `apply`, and marks them changed.
fn change(lua: &Lua, apply: impl FnOnce(&mut GraphicsSettings, &Capabilities)) {
    if let Some(mut graphics) = lua.app_data_mut::<UserGraphics>() {
        let graphics = &mut *graphics;
        apply(&mut graphics.settings, &graphics.capabilities);
        graphics.changed = true;
    }
}

/// The item of `enum_type` an enum property reads as.
fn item(enum_type: EnumType, name: &'static str) -> LuaEnumItem {
    LuaEnumItem { enum_type, name }
}

/// What a script set an enum override to: one of `all` (by its item name
/// in `enum_type`), or `None` for nil, which goes back to the preset's.
pub(crate) fn enum_choice<T: Copy>(
    lua: &Lua,
    property: &str,
    enum_type: EnumType,
    all: &[T],
    name_of: fn(T) -> &'static str,
    value: mlua::Value,
) -> mlua::Result<Option<T>> {
    if value.is_nil() {
        return Ok(None);
    }
    let chosen = LuaEnumItem::from_lua(value.clone(), lua)
        .ok()
        .filter(|item| item.enum_type == enum_type)
        .and_then(|item| all.iter().copied().find(|&each| name_of(each) == item.name));
    chosen.map(Some).ok_or_else(|| {
        let enum_name = enum_type.name();
        mlua::Error::runtime(format!(
            "UserGameSettings.{property} must be an Enum.{enum_name}, such as Enum.{enum_name}.{}, \
             or nil for the preset's, not a {}",
            name_of(all[all.len() - 1]),
            type_name(lua, &value)
        ))
    })
}

/// What a script set a number override to, or `None` for nil.
fn number_choice(lua: &Lua, property: &str, value: mlua::Value) -> mlua::Result<Option<f32>> {
    let number = match value {
        mlua::Value::Nil => return Ok(None),
        mlua::Value::Integer(n) => n as f64,
        mlua::Value::Number(n) => n,
        ref other => {
            return Err(mlua::Error::runtime(format!(
                "UserGameSettings.{property} must be a number, or nil for the preset's, not a {}",
                type_name(lua, other)
            )));
        }
    };
    if !number.is_finite() {
        return Err(mlua::Error::runtime(format!(
            "UserGameSettings.{property} must be a finite number, not {number}"
        )));
    }
    Ok(Some(number as f32))
}

/// What a script set an on-or-off override to, or `None` for nil.
fn bool_choice(lua: &Lua, property: &str, value: mlua::Value) -> mlua::Result<Option<bool>> {
    match value {
        mlua::Value::Nil => Ok(None),
        mlua::Value::Boolean(on) => Ok(Some(on)),
        ref other => Err(mlua::Error::runtime(format!(
            "UserGameSettings.{property} must be true, false, or nil for the preset's, not a {}",
            type_name(lua, other)
        ))),
    }
}

impl UserData for LuaUserGameSettings {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("GraphicsQuality", |lua, _| {
            let settings = settings(lua);
            let name = if settings.automatic {
                AUTOMATIC
            } else {
                settings.quality.label()
            };
            Ok(item(EnumType::GraphicsQuality, name))
        });
        fields.add_field_method_set("GraphicsQuality", |lua, _, value: mlua::Value| {
            let chosen = LuaEnumItem::from_lua(value.clone(), lua)
                .ok()
                .filter(|item| item.enum_type == EnumType::GraphicsQuality);
            let Some(chosen) = chosen else {
                return Err(mlua::Error::runtime(format!(
                    "UserGameSettings.GraphicsQuality must be an Enum.GraphicsQuality, such as \
                     Enum.GraphicsQuality.High, not a {}",
                    type_name(lua, &value)
                )));
            };
            // The overrides stay, as when the preset changes in the editor.
            change(lua, |settings, capabilities| {
                let quality = Quality::ALL
                    .into_iter()
                    .find(|quality| quality.label() == chosen.name);
                (settings.quality, settings.automatic) = match quality {
                    Some(quality) => (quality, false),
                    None => (GraphicsSettings::automatic(capabilities).quality, true),
                };
            });
            Ok(())
        });

        fields.add_field_method_get("ShadowQuality", |lua, _| {
            let name = settings(lua).shadow_quality().label();
            Ok(item(EnumType::ShadowQuality, name))
        });
        fields.add_field_method_set("ShadowQuality", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "ShadowQuality",
                EnumType::ShadowQuality,
                &ShadowQuality::ALL,
                ShadowQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.shadow_quality = chosen);
            Ok(())
        });

        fields.add_field_method_get("ShadowDistance", |lua, _| {
            Ok(f64::from(settings(lua).shadow_distance()))
        });
        fields.add_field_method_set("ShadowDistance", |lua, _, value: mlua::Value| {
            let chosen = number_choice(lua, "ShadowDistance", value)?;
            change(lua, |settings, _| {
                settings.shadow_distance = chosen.map(|distance| distance.max(0.0));
            });
            Ok(())
        });

        fields.add_field_method_get("PostProcessing", |lua, _| {
            Ok(settings(lua).post_processing())
        });
        fields.add_field_method_set("PostProcessing", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "PostProcessing", value)?;
            change(lua, |settings, _| settings.post_processing = chosen);
            Ok(())
        });

        fields.add_field_method_get("RenderScale", |lua, _| {
            Ok(f64::from(settings(lua).render_scale()))
        });
        fields.add_field_method_set("RenderScale", |lua, _, value: mlua::Value| {
            let chosen = number_choice(lua, "RenderScale", value)?;
            change(lua, |settings, _| {
                settings.render_scale = chosen.map(|scale| {
                    scale.clamp(*RENDER_SCALE_RANGE.start(), *RENDER_SCALE_RANGE.end())
                });
            });
            Ok(())
        });

        // Dynamic resolution (PI-4): the frame rate it holds, or nil for off.
        fields.add_field_method_get("DynamicResolutionFrameRate", |lua, _| {
            Ok(settings(lua)
                .dynamic_resolution
                .map(|dynamic| f64::from(dynamic.checked().target_fps)))
        });
        fields.add_field_method_set(
            "DynamicResolutionFrameRate",
            |lua, _, value: mlua::Value| {
                let chosen = number_choice(lua, "DynamicResolutionFrameRate", value)?;
                change(lua, |settings, _| {
                    settings.dynamic_resolution = chosen.map(|target_fps| {
                        DynamicResolution {
                            target_fps,
                            ..settings.dynamic_resolution.unwrap_or_default()
                        }
                        .checked()
                    });
                });
                Ok(())
            },
        );

        // Its lowest and highest render scale. They belong to dynamic
        // resolution, so they can only be set while it's on.
        for (property, is_min) in [
            ("DynamicResolutionMinScale", true),
            ("DynamicResolutionMaxScale", false),
        ] {
            fields.add_field_method_get(property, move |lua, _| {
                let dynamic = settings(lua)
                    .dynamic_resolution
                    .unwrap_or_default()
                    .checked();
                Ok(f64::from(if is_min {
                    dynamic.min_scale
                } else {
                    dynamic.max_scale
                }))
            });
            fields.add_field_method_set(property, move |lua, _, value: mlua::Value| {
                let chosen = number_choice(lua, property, value)?;
                let Some(dynamic) = settings(lua).dynamic_resolution else {
                    return Err(mlua::Error::runtime(format!(
                        "UserGameSettings.{property} can only be set while dynamic resolution \
                         is on: set DynamicResolutionFrameRate first"
                    )));
                };
                let defaults = DynamicResolution::default();
                let mut next = dynamic;
                if is_min {
                    next.min_scale = chosen.unwrap_or(defaults.min_scale);
                } else {
                    next.max_scale = chosen.unwrap_or(defaults.max_scale);
                }
                change(lua, |settings, _| {
                    settings.dynamic_resolution = Some(next.checked());
                });
                Ok(())
            });
        }

        fields.add_field_method_get("TextureQuality", |lua, _| {
            let name = settings(lua).texture_quality().label();
            Ok(item(EnumType::TextureQuality, name))
        });
        fields.add_field_method_set("TextureQuality", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "TextureQuality",
                EnumType::TextureQuality,
                &TextureQuality::ALL,
                TextureQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.texture_quality = chosen);
            Ok(())
        });

        // Megabytes (MiB) of GPU memory textures may take: the override,
        // or the preset's (what the card allows isn't counted here).
        fields.add_field_method_get("TextureBudget", |lua, _| {
            Ok(f64::from(settings(lua).texture_budget()))
        });
        fields.add_field_method_set("TextureBudget", |lua, _, value: mlua::Value| {
            let chosen = number_choice(lua, "TextureBudget", value)?;
            change(lua, |settings, _| {
                settings.texture_budget = chosen.map(|budget| {
                    (budget.round() as u32)
                        .clamp(*TEXTURE_BUDGET_RANGE.start(), *TEXTURE_BUDGET_RANGE.end())
                });
            });
            Ok(())
        });

        fields.add_field_method_get("AntiAliasing", |lua, _| {
            let name = anti_aliasing_name(settings(lua).anti_aliasing());
            Ok(item(EnumType::AntiAliasing, name))
        });
        fields.add_field_method_set("AntiAliasing", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "AntiAliasing",
                EnumType::AntiAliasing,
                &AntiAliasing::ALL,
                anti_aliasing_name,
                value,
            )?;
            change(lua, |settings, _| settings.anti_aliasing = chosen);
            Ok(())
        });

        fields.add_field_method_get("AmbientOcclusion", |lua, _| {
            let name = settings(lua).ambient_occlusion().label();
            Ok(item(EnumType::AmbientOcclusion, name))
        });
        fields.add_field_method_set("AmbientOcclusion", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "AmbientOcclusion",
                EnumType::AmbientOcclusion,
                &AmbientOcclusion::ALL,
                AmbientOcclusion::label,
                value,
            )?;
            change(lua, |settings, _| settings.ambient_occlusion = chosen);
            Ok(())
        });

        fields.add_field_method_get("ReflectionQuality", |lua, _| {
            let name = settings(lua).reflection_quality().label();
            Ok(item(EnumType::ReflectionQuality, name))
        });
        fields.add_field_method_set("ReflectionQuality", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "ReflectionQuality",
                EnumType::ReflectionQuality,
                &ReflectionQuality::ALL,
                ReflectionQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.reflection_quality = chosen);
            Ok(())
        });

        fields.add_field_method_get("CloudQuality", |lua, _| {
            let name = settings(lua).cloud_quality().label();
            Ok(item(EnumType::CloudQuality, name))
        });
        fields.add_field_method_set("CloudQuality", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "CloudQuality",
                EnumType::CloudQuality,
                &CloudQuality::ALL,
                CloudQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.cloud_quality = chosen);
            Ok(())
        });

        fields.add_field_method_get("GrassDetail", |lua, _| {
            let name = settings(lua).grass_detail().label();
            Ok(item(EnumType::GrassDetail, name))
        });
        fields.add_field_method_set("GrassDetail", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "GrassDetail",
                EnumType::GrassDetail,
                &GrassDetail::ALL,
                GrassDetail::label,
                value,
            )?;
            change(lua, |settings, _| settings.grass_detail = chosen);
            Ok(())
        });

        fields.add_field_method_get("ContactShadows", |lua, _| {
            Ok(settings(lua).contact_shadows())
        });
        fields.add_field_method_set("ContactShadows", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "ContactShadows", value)?;
            change(lua, |settings, _| settings.contact_shadows = chosen);
            Ok(())
        });

        fields.add_field_method_get("ShadowLOD", |lua, _| Ok(settings(lua).shadow_lod()));
        fields.add_field_method_set("ShadowLOD", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "ShadowLOD", value)?;
            change(lua, |settings, _| settings.shadow_lod = chosen);
            Ok(())
        });

        fields.add_field_method_get("ScreenSpaceReflections", |lua, _| {
            Ok(settings(lua).screen_space_reflections())
        });
        fields.add_field_method_set("ScreenSpaceReflections", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "ScreenSpaceReflections", value)?;
            change(lua, |settings, _| {
                settings.screen_space_reflections = chosen
            });
            Ok(())
        });

        fields.add_field_method_get("CameraReflectionProbe", |lua, _| {
            Ok(settings(lua).camera_reflection_probe())
        });
        fields.add_field_method_set("CameraReflectionProbe", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "CameraReflectionProbe", value)?;
            change(lua, |settings, _| settings.camera_reflection_probe = chosen);
            Ok(())
        });

        fields.add_field_method_get("WetReflections", |lua, _| {
            Ok(settings(lua).wet_reflections())
        });
        fields.add_field_method_set("WetReflections", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "WetReflections", value)?;
            change(lua, |settings, _| settings.wet_reflections = chosen);
            Ok(())
        });

        fields.add_field_method_get("RealtimeGI", |lua, _| Ok(settings(lua).realtime_gi()));
        fields.add_field_method_set("RealtimeGI", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "RealtimeGI", value)?;
            change(lua, |settings, _| settings.realtime_gi = chosen);
            Ok(())
        });

        fields.add_field_method_get(
            "ScreenSpaceGI",
            |lua, _| Ok(settings(lua).screen_space_gi()),
        );
        fields.add_field_method_set("ScreenSpaceGI", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "ScreenSpaceGI", value)?;
            change(lua, |settings, _| settings.screen_space_gi = chosen);
            Ok(())
        });

        fields.add_field_method_get("VolumetricFog", |lua, _| Ok(settings(lua).volumetric_fog()));
        fields.add_field_method_set("VolumetricFog", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "VolumetricFog", value)?;
            change(lua, |settings, _| settings.volumetric_fog = chosen);
            Ok(())
        });

        fields.add_field_method_get("DepthOfField", |lua, _| {
            let name = settings(lua).depth_of_field().label();
            Ok(item(EnumType::DepthOfField, name))
        });
        fields.add_field_method_set("DepthOfField", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "DepthOfField",
                EnumType::DepthOfField,
                &DepthOfFieldQuality::ALL,
                DepthOfFieldQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.depth_of_field = chosen);
            Ok(())
        });

        fields.add_field_method_get("Vignette", |lua, _| Ok(settings(lua).vignette()));
        fields.add_field_method_set("Vignette", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "Vignette", value)?;
            change(lua, |settings, _| settings.vignette = chosen);
            Ok(())
        });

        fields.add_field_method_get("FilmGrain", |lua, _| Ok(settings(lua).film_grain()));
        fields.add_field_method_set("FilmGrain", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "FilmGrain", value)?;
            change(lua, |settings, _| settings.film_grain = chosen);
            Ok(())
        });

        fields.add_field_method_get("ChromaticAberration", |lua, _| {
            Ok(settings(lua).chromatic_aberration())
        });
        fields.add_field_method_set("ChromaticAberration", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "ChromaticAberration", value)?;
            change(lua, |settings, _| settings.chromatic_aberration = chosen);
            Ok(())
        });

        fields.add_field_method_get("Sharpen", |lua, _| Ok(settings(lua).sharpen()));
        fields.add_field_method_set("Sharpen", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "Sharpen", value)?;
            change(lua, |settings, _| settings.sharpen = chosen);
            Ok(())
        });

        fields.add_field_method_get("SunRays", |lua, _| Ok(settings(lua).sun_rays()));
        fields.add_field_method_set("SunRays", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "SunRays", value)?;
            change(lua, |settings, _| settings.sun_rays = chosen);
            Ok(())
        });

        fields.add_field_method_get("LensFlare", |lua, _| Ok(settings(lua).lens_flare()));
        fields.add_field_method_set("LensFlare", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "LensFlare", value)?;
            change(lua, |settings, _| settings.lens_flare = chosen);
            Ok(())
        });

        fields.add_field_method_get("MotionBlur", |lua, _| {
            let name = settings(lua).motion_blur().label();
            Ok(item(EnumType::MotionBlur, name))
        });
        fields.add_field_method_set("MotionBlur", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "MotionBlur",
                EnumType::MotionBlur,
                &MotionBlurQuality::ALL,
                MotionBlurQuality::label,
                value,
            )?;
            change(lua, |settings, _| settings.motion_blur = chosen);
            Ok(())
        });

        // Upscaling (docs/rendering/upscaling.md): the upscaler, the named
        // render scales and the upscale's sharpness.
        fields.add_field_method_get("Upscaler", |lua, _| {
            let name = settings(lua).upscaler().script_name();
            Ok(item(EnumType::Upscaler, name))
        });
        fields.add_field_method_set("Upscaler", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "Upscaler",
                EnumType::Upscaler,
                &Upscaler::ALL,
                Upscaler::script_name,
                value,
            )?;
            change(lua, |settings, _| settings.upscaler = chosen);
            Ok(())
        });
        // A named render scale: reading gives the render scale's mode
        // (Custom for any other scale), setting one sets RenderScale (Custom
        // leaves it as it is, nil goes back to the preset's scale).
        fields.add_field_method_get("UpscalingMode", |lua, _| {
            let mode = UpscalingMode::of_scale(settings(lua).render_scale());
            Ok(item(EnumType::UpscalingMode, mode.script_name()))
        });
        fields.add_field_method_set("UpscalingMode", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "UpscalingMode",
                EnumType::UpscalingMode,
                &UpscalingMode::ALL,
                UpscalingMode::script_name,
                value,
            )?;
            match chosen {
                None => change(lua, |settings, _| settings.render_scale = None),
                Some(mode) => {
                    if let Some(scale) = mode.scale() {
                        change(lua, |settings, _| settings.render_scale = Some(scale));
                    }
                }
            }
            Ok(())
        });
        fields.add_field_method_get("UpscaleSharpness", |lua, _| {
            Ok(f64::from(settings(lua).upscale_sharpness()))
        });
        fields.add_field_method_set("UpscaleSharpness", |lua, _, value: mlua::Value| {
            let chosen = number_choice(lua, "UpscaleSharpness", value)?;
            change(lua, |settings, _| {
                settings.upscale_sharpness = chosen.map(|sharpness| {
                    sharpness.clamp(
                        *UPSCALE_SHARPNESS_RANGE.start(),
                        *UPSCALE_SHARPNESS_RANGE.end(),
                    )
                })
            });
            Ok(())
        });

        fields.add_field_method_get("RayTracedShadows", |lua, _| {
            let name = settings(lua).ray_traced_shadows().label();
            Ok(item(EnumType::RayTracedShadows, name))
        });
        fields.add_field_method_set("RayTracedShadows", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "RayTracedShadows",
                EnumType::RayTracedShadows,
                &RayTracedShadows::ALL,
                RayTracedShadows::label,
                value,
            )?;
            change(lua, |settings, _| settings.ray_traced_shadows = chosen);
            Ok(())
        });

        fields.add_field_method_get("RayTracedShadowResolution", |lua, _| {
            let name = settings(lua).ray_traced_shadow_resolution().label();
            Ok(item(EnumType::RayTracedShadowResolution, name))
        });
        fields.add_field_method_set("RayTracedShadowResolution", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "RayTracedShadowResolution",
                EnumType::RayTracedShadowResolution,
                &RayShadowResolution::ALL,
                RayShadowResolution::label,
                value,
            )?;
            change(lua, |settings, _| {
                settings.ray_traced_shadow_resolution = chosen
            });
            Ok(())
        });

        fields.add_field_method_get("RayTracingDistance", |lua, _| {
            Ok(f64::from(settings(lua).ray_tracing_distance()))
        });
        fields.add_field_method_set("RayTracingDistance", |lua, _, value: mlua::Value| {
            let chosen = number_choice(lua, "RayTracingDistance", value)?;
            change(lua, |settings, _| {
                settings.ray_tracing_distance = chosen.map(|distance| {
                    distance.clamp(
                        *RAY_TRACING_DISTANCE_RANGE.start(),
                        *RAY_TRACING_DISTANCE_RANGE.end(),
                    )
                });
            });
            Ok(())
        });

        fields.add_field_method_get("RayTracedAmbientOcclusion", |lua, _| {
            let name = settings(lua).ray_traced_ambient_occlusion().label();
            Ok(item(EnumType::RayTracedAmbientOcclusion, name))
        });
        fields.add_field_method_set("RayTracedAmbientOcclusion", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "RayTracedAmbientOcclusion",
                EnumType::RayTracedAmbientOcclusion,
                &RayTracedAmbientOcclusion::ALL,
                RayTracedAmbientOcclusion::label,
                value,
            )?;
            change(lua, |settings, _| {
                settings.ray_traced_ambient_occlusion = chosen
            });
            Ok(())
        });

        fields.add_field_method_get("RayTracedGlobalIllumination", |lua, _| {
            let name = settings(lua).ray_traced_global_illumination().label();
            Ok(item(EnumType::RayTracedGlobalIllumination, name))
        });
        fields.add_field_method_set(
            "RayTracedGlobalIllumination",
            |lua, _, value: mlua::Value| {
                let chosen = enum_choice(
                    lua,
                    "RayTracedGlobalIllumination",
                    EnumType::RayTracedGlobalIllumination,
                    &RayTracedGlobalIllumination::ALL,
                    RayTracedGlobalIllumination::label,
                    value,
                )?;
                change(lua, |settings, _| {
                    settings.ray_traced_global_illumination = chosen
                });
                Ok(())
            },
        );

        fields.add_field_method_get("RayTracedReflections", |lua, _| {
            let name = settings(lua).ray_traced_reflections().label();
            Ok(item(EnumType::RayTracedReflections, name))
        });
        fields.add_field_method_set("RayTracedReflections", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "RayTracedReflections",
                EnumType::RayTracedReflections,
                &RayTracedReflections::ALL,
                RayTracedReflections::label,
                value,
            )?;
            change(lua, |settings, _| settings.ray_traced_reflections = chosen);
            Ok(())
        });

        // Hardware ray tracing opens the GPU with ray queries, so a change
        // is saved now and takes effect at the game's next start (RL2).
        fields.add_field_method_get("HardwareRayTracing", |lua, _| {
            Ok(settings(lua).ray_tracing())
        });
        fields.add_field_method_set("HardwareRayTracing", |lua, _, value: mlua::Value| {
            let chosen = bool_choice(lua, "HardwareRayTracing", value)?;
            change(lua, |settings, _| settings.ray_tracing = chosen);
            Ok(())
        });
        fields.add_field_method_get("RayTracingSupported", |lua, _| {
            Ok(capabilities(lua).ray_tracing_offered)
        });
        fields.add_field_method_get("RayTracingActive", |lua, _| {
            Ok(capabilities(lua).ray_queries)
        });

        // The window's mode, for the host to apply (hosts without a window
        // of their own say it isn't supported).
        fields.add_field_method_get("DisplayMode", |lua, _| {
            let mode = lua
                .app_data_ref::<UserDisplay>()
                .map(|display| display.mode)
                .unwrap_or_default();
            Ok(item(EnumType::DisplayMode, mode.name()))
        });
        fields.add_field_method_set("DisplayMode", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "DisplayMode",
                EnumType::DisplayMode,
                &DisplayMode::ALL,
                DisplayMode::name,
                value,
            )?
            .unwrap_or_default();
            if let Some(mut display) = lua.app_data_mut::<UserDisplay>()
                && display.mode != chosen
            {
                display.mode = chosen;
                display.changed = true;
            }
            Ok(())
        });
        fields.add_field_method_get("DisplayModeSupported", |lua, _| {
            Ok(lua
                .app_data_ref::<UserDisplay>()
                .is_some_and(|display| display.supported))
        });

        // How the player moves in a VR headset (`xr_settings.rs`).
        crate::xr_settings::add_fields(fields);

        fields.add_field_method_get("MasterVolume", |lua, _| Ok(world(lua)?.master_volume()));
        fields.add_field_method_set("MasterVolume", |lua, _, value: mlua::Value| {
            let volume = match value {
                mlua::Value::Integer(n) => n as f64,
                mlua::Value::Number(n) if n.is_finite() => n,
                ref other => {
                    return Err(mlua::Error::runtime(format!(
                        "UserGameSettings.MasterVolume must be a number from 0 to 1, not {}",
                        type_name(lua, other)
                    )));
                }
            };
            world_mut(lua)?.set_master_volume(volume);
            Ok(())
        });

        // The player's look settings (EA05-04): SaveService settings beside
        // the rebinds, which the input map hands the built-in controllers.
        for (property, setting) in [
            ("MouseSensitivity", MOUSE_SENSITIVITY_SETTING),
            ("GamepadLookSensitivity", GAMEPAD_LOOK_SENSITIVITY_SETTING),
        ] {
            fields.add_field_method_get(property, move |lua, _| {
                let look = look_settings(lua)?;
                Ok(f64::from(if setting == MOUSE_SENSITIVITY_SETTING {
                    look.mouse_sensitivity
                } else {
                    look.gamepad_sensitivity
                }))
            });
            fields.add_field_method_set(property, move |lua, _, value: mlua::Value| {
                let chosen = match value {
                    mlua::Value::Nil => None,
                    mlua::Value::Integer(n) => clamp_sensitivity(n as f64),
                    mlua::Value::Number(n) if n.is_finite() => clamp_sensitivity(n),
                    ref other => {
                        return Err(mlua::Error::runtime(format!(
                            "UserGameSettings.{property} must be a number from 0.1 to 10 \
                             (1 is the usual speed), or nil for 1, not {}",
                            type_name(lua, other)
                        )));
                    }
                }
                .map(|n| Value::Number(f64::from(n)));
                set_look_setting(lua, setting, chosen)
            });
        }
        fields.add_field_method_get("InvertLook", |lua, _| Ok(look_settings(lua)?.invert));
        fields.add_field_method_set("InvertLook", |lua, _, value: mlua::Value| {
            let chosen = match value {
                mlua::Value::Nil => None,
                mlua::Value::Boolean(on) => Some(Value::Bool(on)),
                ref other => {
                    return Err(mlua::Error::runtime(format!(
                        "UserGameSettings.InvertLook must be true or false, not a {}",
                        type_name(lua, other)
                    )));
                }
            };
            set_look_setting(lua, INVERT_LOOK_SETTING, chosen)
        });
        // How much a body camera moves (2026-12-25): 0 to 1, 1 the usual.
        fields.add_field_method_get("CameraMotion", |lua, _| {
            Ok(f64::from(look_settings(lua)?.camera_motion))
        });
        fields.add_field_method_set("CameraMotion", |lua, _, value: mlua::Value| {
            let chosen = match value {
                mlua::Value::Nil => None,
                mlua::Value::Integer(n) => Some((n as f64).clamp(0.0, 1.0)),
                mlua::Value::Number(n) if n.is_finite() => Some(n.clamp(0.0, 1.0)),
                ref other => {
                    return Err(mlua::Error::runtime(format!(
                        "UserGameSettings.CameraMotion must be a number from 0 (still) to 1 \
                         (all of it), or nil for 1, not {}",
                        type_name(lua, other)
                    )));
                }
            };
            set_look_setting(lua, CAMERA_MOTION_SETTING, chosen.map(Value::Number))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("UserGameSettings"));
    }
}
