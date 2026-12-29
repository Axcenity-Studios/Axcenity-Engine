//! Tests for `UserGameSettings`: LocalScripts reading and changing the
//! player's graphics settings, and the host taking the change.

use axcenity_core::{ClassName, World};
use axcenity_render_types::{
    AmbientOcclusion, AntiAliasing, Capabilities, CloudQuality, GraphicsSettings, Quality,
    ReflectionQuality, ShadowQuality, TextureQuality,
};

use super::*;

/// Starts `source` as a LocalScript (or a Script, for a `.server.lua` path)
/// and returns what it printed, errors starting with `error: `.
fn run(runtime: &mut ScriptRuntime, world: &mut World, path: &str, source: &str) -> Vec<String> {
    let (class, service) = if path.ends_with(".client.lua") {
        (ClassName::LocalScript, world.starter_player_scripts())
    } else {
        (ClassName::Script, world.server_script_service())
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(service)).unwrap();
    runtime.start_script(world, script, path, source);
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

#[test]
fn a_local_script_reads_the_settings_the_host_gave() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let settings = GraphicsSettings {
        shadow_quality: Some(ShadowQuality::Low),
        render_scale: Some(1.5),
        ..GraphicsSettings::preset(Quality::Medium)
    };
    runtime.set_graphics(&settings, &Capabilities::default());
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/read.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.GraphicsQuality, s.ShadowQuality, s.ShadowDistance, s.PostProcessing)
        print(s.RenderScale, s.TextureQuality, s.AntiAliasing, s.AmbientOcclusion)
        print(s.ReflectionQuality, s.ContactShadows, s.RealtimeGI, s.VolumetricFog)
        print(s.CloudQuality)
        print(s == game.UserGameSettings, tostring(s))",
    );
    assert_eq!(
        printed,
        [
            "Enum.GraphicsQuality.Medium\tEnum.ShadowQuality.Low\t100\ttrue",
            "1.5\tEnum.TextureQuality.Half\tEnum.AntiAliasing.FXAA\tEnum.AmbientOcclusion.Low",
            "Enum.ReflectionQuality.Medium\tfalse\tfalse\tfalse",
            "Enum.CloudQuality.Medium",
            "false\tUserGameSettings",
        ]
    );
    // Telling scripts isn't a change for the host to apply.
    assert_eq!(runtime.take_graphics_change(), None);
}

#[test]
fn setting_the_quality_and_overrides_is_a_change_the_host_takes_once() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(&GraphicsSettings::default(), &Capabilities::default());
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/menu.client.lua",
        "local s = game:GetService('UserGameSettings')
        s.ShadowQuality = Enum.ShadowQuality.Off
        s.GraphicsQuality = Enum.GraphicsQuality.Low
        s.AntiAliasing = Enum.AntiAliasing.MSAA2
        s.TextureQuality = Enum.TextureQuality.Full
        s.AmbientOcclusion = Enum.AmbientOcclusion.High
        s.ReflectionQuality = Enum.ReflectionQuality.Ultra
        s.CloudQuality = Enum.CloudQuality.Low
        s.GrassDetail = Enum.GrassDetail.Low
        s.PostProcessing = true
        s.ContactShadows = false
        s.RealtimeGI = true
        s.VolumetricFog = true
        s.ShadowDistance = 40
        s.RenderScale = 5
        print(s.GraphicsQuality, s.ShadowQuality, s.RenderScale)",
    );
    assert_eq!(
        printed,
        ["Enum.GraphicsQuality.Low\tEnum.ShadowQuality.Off\t2"]
    );
    // Changing the preset kept the shadow override, as in the editor.
    let expected = GraphicsSettings {
        quality: Quality::Low,
        automatic: false,
        shadow_quality: Some(ShadowQuality::Off),
        shadow_distance: Some(40.0),
        post_processing: Some(true),
        render_scale: Some(2.0),
        texture_quality: Some(TextureQuality::Full),
        texture_budget: None,
        anti_aliasing: Some(AntiAliasing::Msaa2),
        ambient_occlusion: Some(AmbientOcclusion::High),
        reflection_quality: Some(ReflectionQuality::Ultra),
        contact_shadows: Some(false),
        realtime_gi: Some(true),
        volumetric_fog: Some(true),
        cloud_quality: Some(CloudQuality::Low),
        grass_detail: Some(axcenity_render_types::GrassDetail::Low),
        ..GraphicsSettings::default()
    };
    assert_eq!(runtime.take_graphics_change(), Some(expected.clone()));
    assert_eq!(runtime.take_graphics_change(), None);

    // nil goes back to the preset's value.
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/reset.client.lua",
        "local s = game:GetService('UserGameSettings')
        s.ShadowQuality = nil
        s.ShadowDistance = nil
        print(s.ShadowQuality, s.ShadowDistance)",
    );
    assert_eq!(printed, ["Enum.ShadowQuality.Low\t75"]);
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(
        (change.shadow_quality, change.shadow_distance),
        (None, None)
    );
}

#[test]
fn each_lens_effect_has_its_own_setting_for_local_scripts() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(
        &GraphicsSettings::preset(Quality::Low),
        &Capabilities::default(),
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/lens.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.DepthOfField, s.Vignette, s.FilmGrain, s.ChromaticAberration, s.Sharpen, s.SunRays)
        s.DepthOfField = Enum.DepthOfField.High
        s.Vignette = true
        s.FilmGrain = true
        s.ChromaticAberration = false
        s.Sharpen = true
        s.SunRays = true
        print(s.DepthOfField, s.Vignette, s.FilmGrain, s.ChromaticAberration, s.Sharpen, s.SunRays)
        s.DepthOfField = Enum.DepthOfField.Low
        print(s.DepthOfField)
        print(pcall(function() s.DepthOfField = Enum.CloudQuality.Low end))",
    );
    assert_eq!(
        printed[0],
        "Enum.DepthOfField.Off	false	false	false	false	false"
    );
    assert_eq!(
        printed[1],
        "Enum.DepthOfField.High	true	true	false	true	true"
    );
    assert_eq!(printed[2], "Enum.DepthOfField.Low");
    assert!(printed[3].starts_with("false	"), "{printed:?}");
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(
        change,
        GraphicsSettings {
            depth_of_field: Some(axcenity_render_types::DepthOfFieldQuality::Low),
            vignette: Some(true),
            film_grain: Some(true),
            chromatic_aberration: Some(false),
            sharpen: Some(true),
            sun_rays: Some(true),
            ..GraphicsSettings::preset(Quality::Low)
        }
    );
}

#[test]
fn taa_and_motion_blur_are_settings_for_local_scripts() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(
        &GraphicsSettings::preset(Quality::Medium),
        &Capabilities::default(),
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/motion.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.AntiAliasing, s.MotionBlur)
        s.AntiAliasing = Enum.AntiAliasing.TAA
        s.MotionBlur = Enum.MotionBlur.High
        print(s.AntiAliasing, s.MotionBlur)
        s.MotionBlur = Enum.MotionBlur.Off
        print(s.MotionBlur)
        print(pcall(function() s.MotionBlur = Enum.DepthOfField.Low end))",
    );
    assert_eq!(printed[0], "Enum.AntiAliasing.FXAA	Enum.MotionBlur.Low");
    assert_eq!(printed[1], "Enum.AntiAliasing.TAA	Enum.MotionBlur.High");
    assert_eq!(printed[2], "Enum.MotionBlur.Off");
    assert!(printed[3].starts_with("false	"), "{printed:?}");
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(
        change,
        GraphicsSettings {
            anti_aliasing: Some(axcenity_render_types::AntiAliasing::Taa),
            motion_blur: Some(axcenity_render_types::MotionBlurQuality::Off),
            ..GraphicsSettings::preset(Quality::Medium)
        }
    );
}

#[test]
fn ray_traced_shadows_are_a_setting_for_local_scripts() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(
        &GraphicsSettings::preset(Quality::High),
        &Capabilities::default(),
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/rays.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.RayTracedShadows, s.RayTracedAmbientOcclusion, s.RayTracedGlobalIllumination)
        print(s.RayTracedReflections)
        s.RayTracedShadows = Enum.RayTracedShadows.Medium
        s.RayTracedAmbientOcclusion = Enum.RayTracedAmbientOcclusion.High
        s.RayTracedGlobalIllumination = Enum.RayTracedGlobalIllumination.Low
        s.RayTracedReflections = Enum.RayTracedReflections.Medium
        print(s.RayTracedShadows, s.RayTracedAmbientOcclusion, s.RayTracedGlobalIllumination)
        print(s.RayTracedReflections)
        print(pcall(function() s.RayTracedShadows = Enum.MotionBlur.Low end))",
    );
    assert_eq!(
        printed[0],
        "Enum.RayTracedShadows.Off\tEnum.RayTracedAmbientOcclusion.Off\tEnum.RayTracedGlobalIllumination.Off"
    );
    assert_eq!(printed[1], "Enum.RayTracedReflections.Off");
    assert_eq!(
        printed[2],
        "Enum.RayTracedShadows.Medium\tEnum.RayTracedAmbientOcclusion.High\tEnum.RayTracedGlobalIllumination.Low"
    );
    assert_eq!(printed[3], "Enum.RayTracedReflections.Medium");
    assert!(printed[4].starts_with("false\t"), "{printed:?}");
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(
        change,
        GraphicsSettings {
            ray_traced_shadows: Some(axcenity_render_types::RayTracedShadows::Medium),
            ray_traced_ambient_occlusion: Some(
                axcenity_render_types::RayTracedAmbientOcclusion::High
            ),
            ray_traced_global_illumination: Some(
                axcenity_render_types::RayTracedGlobalIllumination::Low
            ),
            ray_traced_reflections: Some(axcenity_render_types::RayTracedReflections::Medium),
            ..GraphicsSettings::preset(Quality::High)
        }
    );
}

#[test]
fn automatic_picks_the_machines_quality() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let software = Capabilities {
        software: true,
        ..Capabilities::default()
    };
    runtime.set_graphics(&GraphicsSettings::preset(Quality::Ultra), &software);
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/auto.client.lua",
        "local s = game:GetService('UserGameSettings')
        s.GraphicsQuality = Enum.GraphicsQuality.Automatic
        print(s.GraphicsQuality, s.ShadowQuality)",
    );
    assert_eq!(
        printed,
        ["Enum.GraphicsQuality.Automatic\tEnum.ShadowQuality.Low"]
    );
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!((change.quality, change.automatic), (Quality::Low, true));
}

#[test]
fn wrong_values_are_errors_that_change_nothing() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    for (source, message) in [
        (
            "s.GraphicsQuality = 'High'",
            "UserGameSettings.GraphicsQuality must be an Enum.GraphicsQuality, such as \
             Enum.GraphicsQuality.High, not a string",
        ),
        ("s.GraphicsQuality = nil", "must be an Enum.GraphicsQuality"),
        (
            "s.ShadowQuality = Enum.AntiAliasing.Off",
            "UserGameSettings.ShadowQuality must be an Enum.ShadowQuality, such as \
             Enum.ShadowQuality.Ultra, or nil for the preset's, not a AntiAliasing",
        ),
        (
            "s.ShadowDistance = 'far'",
            "UserGameSettings.ShadowDistance must be a number, or nil for the preset's, not a string",
        ),
        (
            "s.RenderScale = 0/0",
            "UserGameSettings.RenderScale must be a finite number",
        ),
        (
            "s.PostProcessing = 1",
            "UserGameSettings.PostProcessing must be true, false, or nil for the preset's",
        ),
        (
            "s.ContactShadows = 'yes'",
            "UserGameSettings.ContactShadows must be true, false, or nil for the preset's, not a string",
        ),
    ] {
        let printed = run(
            &mut runtime,
            &mut world,
            "scripts/wrong.client.lua",
            &format!("local s = game:GetService('UserGameSettings')\n{source}"),
        );
        assert_eq!(printed.len(), 1, "{source}: {printed:?}");
        assert!(printed[0].contains(message), "{source}: {printed:?}");
    }
    assert_eq!(runtime.take_graphics_change(), None);
}

#[test]
fn a_script_on_the_server_is_told_to_use_a_local_script() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    for source in [
        "local s = game:GetService('UserGameSettings')",
        "local s = game.UserGameSettings",
    ] {
        let printed = run(
            &mut runtime,
            &mut world,
            "scripts/server.server.lua",
            source,
        );
        assert_eq!(printed.len(), 1, "{printed:?}");
        assert!(
            printed[0].contains("UserGameSettings only works in a ClientScript"),
            "{printed:?}"
        );
    }
}

#[test]
fn a_game_turns_hardware_ray_tracing_on_for_its_next_start() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    // A GPU that could ray trace, opened without it this run.
    let gpu = Capabilities {
        ray_tracing_offered: true,
        ..Capabilities::default()
    };
    runtime.set_graphics(&GraphicsSettings::preset(Quality::High), &gpu);
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/rays.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.HardwareRayTracing, s.RayTracingSupported, s.RayTracingActive)
        s.HardwareRayTracing = true
        print(s.HardwareRayTracing, s.RayTracingActive)
        print(pcall(function() s.RayTracingActive = true end))
        print(pcall(function() s.HardwareRayTracing = 'yes' end))",
    );
    assert_eq!(printed[0], "false\ttrue\tfalse");
    assert_eq!(printed[1], "true\tfalse", "active only after a restart");
    assert!(printed[2].starts_with("false"), "{printed:?}");
    assert!(printed[3].starts_with("false\t") && printed[3].contains("HardwareRayTracing"));
    let change = runtime
        .take_graphics_change()
        .expect("the host sees the change");
    assert_eq!(change.ray_tracing, Some(true));
}

#[test]
fn dynamic_resolution_is_a_frame_rate_or_nil_for_off() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(&GraphicsSettings::default(), &Capabilities::default());
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/dynamic.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.DynamicResolutionFrameRate)
        s.DynamicResolutionFrameRate = 5000
        print(s.DynamicResolutionFrameRate)",
    );
    assert_eq!(printed, ["nil", "360"]);
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(
        change.dynamic_resolution,
        Some(axcenity_render_types::DynamicResolution {
            target_fps: 360.0,
            ..Default::default()
        })
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/off.client.lua",
        "local s = game:GetService('UserGameSettings')
        s.DynamicResolutionFrameRate = nil
        print(s.DynamicResolutionFrameRate)",
    );
    assert_eq!(printed, ["nil"]);
    assert_eq!(
        runtime.take_graphics_change().unwrap().dynamic_resolution,
        None
    );
}

/// The scripting coverage pass (2026-11-30): every override the editor's
/// Graphics settings has, a game's own settings menu can set too.
#[test]
fn every_graphics_override_is_a_setting_for_local_scripts() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(
        &GraphicsSettings::preset(Quality::High),
        &Capabilities::default(),
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/more.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.TextureBudget, s.RayTracingDistance, s.RayTracedShadowResolution)
        print(s.ShadowLOD, s.ScreenSpaceReflections, s.CameraReflectionProbe, s.WetReflections)
        print(s.DynamicResolutionMinScale, s.DynamicResolutionMaxScale)
        print(pcall(function() s.DynamicResolutionMinScale = 0.6 end))
        s.TextureBudget = 3000.4
        s.RayTracingDistance = 9000
        s.RayTracedShadowResolution = Enum.RayTracedShadowResolution.Full
        s.ShadowLOD = false
        s.ScreenSpaceReflections = false
        s.CameraReflectionProbe = true
        s.WetReflections = true
        s.DynamicResolutionFrameRate = 90
        s.DynamicResolutionMaxScale = 1.5
        s.DynamicResolutionMinScale = 2
        print(s.TextureBudget, s.RayTracingDistance, s.RayTracedShadowResolution)
        print(s.ShadowLOD, s.ScreenSpaceReflections, s.CameraReflectionProbe, s.WetReflections)
        print(s.DynamicResolutionMinScale, s.DynamicResolutionMaxScale)",
    );
    assert_eq!(printed[0], "1024\t400\tEnum.RayTracedShadowResolution.Half");
    assert_eq!(printed[1], "true\ttrue\tfalse\tfalse");
    assert_eq!(printed[2], "0.5\t1");
    assert!(
        printed[3].starts_with("false\t") && printed[3].contains("set DynamicResolutionFrameRate"),
        "{printed:?}"
    );
    assert_eq!(
        printed[4],
        "3000\t5000\tEnum.RayTracedShadowResolution.Full"
    );
    assert_eq!(printed[5], "false\tfalse\ttrue\ttrue");
    // The lowest is never above the highest.
    assert_eq!(printed[6], "1.5\t1.5");
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(change.texture_budget, Some(3000));
    assert_eq!(change.ray_tracing_distance, Some(5000.0));
    assert_eq!(
        change.ray_traced_shadow_resolution,
        Some(axcenity_render_types::RayShadowResolution::Full)
    );
    assert_eq!(change.shadow_lod, Some(false));
    assert_eq!(change.screen_space_reflections, Some(false));
    assert_eq!(change.camera_reflection_probe, Some(true));
    assert_eq!(change.wet_reflections, Some(true));
    let dynamic = change.dynamic_resolution.unwrap();
    assert_eq!(
        (dynamic.target_fps, dynamic.min_scale, dynamic.max_scale),
        (90.0, 1.5, 1.5)
    );
}

#[test]
fn a_local_script_picks_the_display_mode_for_the_host_to_apply() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_display(DisplayMode::Windowed, true);
    let printed = run(
        &mut runtime,
        &mut world,
        "Display.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.DisplayMode.Name, s.DisplayModeSupported)
        s.DisplayMode = Enum.DisplayMode.Borderless
        print(s.DisplayMode.Name)
        print(pcall(function() s.DisplayMode = 'Huge' end))",
    );
    assert_eq!(printed[0], "Windowed\ttrue");
    assert_eq!(printed[1], "Borderless");
    assert!(printed[2].starts_with("false\t"), "{printed:?}");
    assert_eq!(runtime.take_display_change(), Some(DisplayMode::Borderless));
    assert_eq!(runtime.take_display_change(), None, "taken once");
    // Where the host has no window of its own, it says so.
    runtime.set_display(DisplayMode::Windowed, false);
    let printed = run(
        &mut runtime,
        &mut world,
        "Again.client.lua",
        "print(game:GetService('UserGameSettings').DisplayModeSupported)",
    );
    assert_eq!(printed, ["false"]);
}

#[test]
fn look_settings_are_kept_beside_the_rebinds_and_reach_the_input_map() {
    use axcenity_core::input::{InputMap, LookSettings};

    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_input_map(InputMap::default());
    assert_eq!(runtime.input_map().look, LookSettings::default());
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/look.client.lua",
        "local s = game:GetService('UserGameSettings')
        local saves = game:GetService('SaveService')
        print(s.MouseSensitivity, s.GamepadLookSensitivity, s.InvertLook)
        s.MouseSensitivity = 2
        s.GamepadLookSensitivity = 50
        s.InvertLook = true
        print(s.MouseSensitivity, s.GamepadLookSensitivity, s.InvertLook)
        print(saves:GetSetting('Look/MouseSensitivity'), saves:GetSetting('Look/InvertLook'))
        print(pcall(function() s.MouseSensitivity = 'fast' end))
        print(pcall(function() s.InvertLook = 1 end))
        print(s.MouseSensitivity, s.InvertLook)",
    );
    assert_eq!(printed[0], "1\t1\tfalse");
    assert_eq!(printed[1], "2\t10\ttrue");
    assert_eq!(printed[2], "2\ttrue");
    assert!(
        printed[3].starts_with("false")
            && printed[3].contains("MouseSensitivity must be a number from 0.1 to 10"),
        "{printed:?}"
    );
    assert!(
        printed[4].starts_with("false") && printed[4].contains("InvertLook must be true or false"),
        "{printed:?}"
    );
    assert_eq!(printed[5], "2\ttrue");
    assert_eq!(
        runtime.input_map().look,
        LookSettings {
            mouse_sensitivity: 2.0,
            gamepad_sensitivity: 10.0,
            invert: true,
            camera_motion: 1.0,
        }
    );

    // How much a body camera moves: 0 to 1, kept in range, nil for 1.
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/motion.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.CameraMotion)
        s.CameraMotion = 0.4
        print(s.CameraMotion, game:GetService('SaveService'):GetSetting('Look/CameraMotion'))
        s.CameraMotion = 3
        print(s.CameraMotion)
        print(pcall(function() s.CameraMotion = 'lots' end))",
    );
    assert_eq!(printed[0], "1");
    assert!(printed[1].starts_with("0.4"), "{printed:?}");
    assert_eq!(printed[2], "1");
    assert!(
        printed[3].starts_with("false") && printed[3].contains("CameraMotion must be a number"),
        "{printed:?}"
    );
    run(
        &mut runtime,
        &mut world,
        "scripts/still.client.lua",
        "game:GetService('UserGameSettings').CameraMotion = 0",
    );
    assert_eq!(runtime.input_map().look.camera_motion, 0.0);

    // nil goes back to the usual, and so does SetSetting with nil.
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/reset.client.lua",
        "local s = game:GetService('UserGameSettings')
        s.MouseSensitivity = nil
        game:GetService('SaveService'):SetSetting('Look/InvertLook', nil)
        print(s.MouseSensitivity, s.InvertLook)",
    );
    assert_eq!(printed, ["1\tfalse"]);
    assert_eq!(runtime.input_map().look.gamepad_sensitivity, 10.0);
}

#[test]
fn a_local_script_reads_and_changes_how_someone_moves_in_a_headset() {
    use crate::{XrHand, XrMoveMode, XrSettings, XrTurnMode, XrVignette};

    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    // Nobody is in a headset until the host says so.
    let printed = run(
        &mut runtime,
        &mut world,
        "Flat.client.lua",
        "print(game:GetService('UserGameSettings').XRActive)",
    );
    assert_eq!(printed, ["false"]);

    let kept = XrSettings {
        mode: XrMoveMode::Smooth,
        move_hand: XrHand::Right,
        ..XrSettings::default()
    };
    runtime.set_xr(kept, true);
    let printed = run(
        &mut runtime,
        &mut world,
        "Headset.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.XRActive, s.XRMoveMode.Name, s.XRMoveHand.Name, s.XRSnapAngle)
        s.XRMoveMode = Enum.XRMoveMode.Teleport
        s.XRTurnMode = Enum.XRTurnMode.Smooth
        s.XRVignette = Enum.XRVignette.Strong
        s.XRSnapAngle = 500
        s.XRTurnSpeed = 90
        s.XRSeated = true
        s.XRHandGuides = false
        s.XRMoveHand = nil
        print(s.XRMoveMode.Name, s.XRSnapAngle, s.XRMoveHand.Name)
        print(pcall(function() s.XRMoveMode = 'Flying' end))
        print(pcall(function() s.XRActive = true end))",
    );
    assert_eq!(printed[0], "true\tSmooth\tRight\t45");
    assert_eq!(
        printed[1], "Teleport\t90\tLeft",
        "numbers are held in range"
    );
    assert!(printed[2].starts_with("false\t"), "{printed:?}");
    assert!(printed[3].starts_with("false\t"), "{printed:?}");
    assert_eq!(
        runtime.take_xr_change(),
        Some(XrSettings {
            mode: XrMoveMode::Teleport,
            turn: XrTurnMode::Smooth,
            vignette: XrVignette::Strong,
            snap_degrees: 90.0,
            turn_speed: 90.0,
            seated: true,
            hand_guides: false,
            ..XrSettings::default()
        })
    );
    assert_eq!(runtime.take_xr_change(), None, "taken once");

    // Setting what is already so is no change for the host to keep.
    run(
        &mut runtime,
        &mut world,
        "Same.client.lua",
        "game:GetService('UserGameSettings').XRSeated = true",
    );
    assert_eq!(runtime.take_xr_change(), None);
}

#[test]
fn upscaling_is_a_setting_for_local_scripts_with_named_render_scales() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_graphics(
        &GraphicsSettings::preset(Quality::High),
        &Capabilities::default(),
    );
    let printed = run(
        &mut runtime,
        &mut world,
        "scripts/upscaling.client.lua",
        "local s = game:GetService('UserGameSettings')
        print(s.Upscaler, s.UpscalingMode, s.UpscaleSharpness)
        s.Upscaler = Enum.Upscaler.FSR1
        s.UpscalingMode = Enum.UpscalingMode.Performance
        s.UpscaleSharpness = 4
        print(s.Upscaler, s.UpscalingMode, s.RenderScale, s.UpscaleSharpness)
        s.RenderScale = 0.8
        print(s.UpscalingMode)
        s.UpscalingMode = Enum.UpscalingMode.Custom
        print(s.RenderScale)
        s.UpscalingMode = Enum.UpscalingMode.UltraPerformance
        print(s.UpscalingMode, math.floor(s.RenderScale * 100 + 0.5))
        print(pcall(function() s.Upscaler = Enum.MotionBlur.Low end))",
    );
    assert_eq!(
        printed[0],
        "Enum.Upscaler.Automatic\tEnum.UpscalingMode.Native\t0.8999999761581421"
    );
    assert_eq!(
        printed[1],
        "Enum.Upscaler.FSR1\tEnum.UpscalingMode.Performance\t0.5\t1"
    );
    assert_eq!(printed[2], "Enum.UpscalingMode.Custom");
    assert_eq!(printed[3], "0.800000011920929");
    assert_eq!(printed[4], "Enum.UpscalingMode.UltraPerformance\t33");
    assert!(printed[5].starts_with("false\t"), "{printed:?}");
    let change = runtime.take_graphics_change().unwrap();
    assert_eq!(change.upscaler, Some(axcenity_render_types::Upscaler::Fsr1));
    assert_eq!(change.upscale_sharpness, Some(1.0));
    assert!((change.render_scale.unwrap() - 1.0 / 3.0).abs() < 1e-6);
}
