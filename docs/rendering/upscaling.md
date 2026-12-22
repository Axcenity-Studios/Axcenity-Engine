# Upscaling

Below 100% render scale the scene is drawn smaller than the window and an upscaler takes it to the window's size; the UI is always drawn at the window's size. The settings are plain data in `render-types/src/upscaling.rs`, the passes are FSR 1's in `renderer/post.rs` (`upscale.wgsl`, [post.md](post.md)) and TAA's in `renderer/temporal.rs` ([temporal.md](temporal.md#upscaling-inside-taa)), and the texture mip bias is `renderer/upscaling.rs`. The plan this is stage 1 of (FSR 3 next, then a light mode for phones) is in the project thread "Add FSR and better upscaling".

## The settings

- **Upscaler** (`GraphicsSettings::upscaler`, `Upscaler`; `UserGameSettings.Upscaler`, `Enum.Upscaler`). Automatic at every preset.
  - **Automatic**: Temporal while anti-aliasing is TAA, FSR 1 otherwise: what the engine did before there was a choice, so a machine that never sets it draws as before.
  - **FSR 1** (`FSR1` in scripts): an edge-adaptive upscale and a contrast-adaptive sharpen of the finished picture, written after AMD FidelityFX Super Resolution 1.0's EASU and RCAS (MIT; the notice is in `NOTICE`). The cheapest, and it works with every anti-aliasing mode. With TAA on it no longer gives way to TAA's upscale: TAA runs at the scene's size, then FSR 1 upscales (`TemporalUse::upscale` false, so `TaaTargets` has no output-sized history).
  - **Temporal**: TAA upscales: each window pixel gathers the jittered scene's samples near it over frames into a history at the window's size. Sharper than FSR 1 and it smooths edges itself, so choosing it makes anti-aliasing TAA (`effective` says so in a note when another mode was picked).
- **Upscaling mode** (`UpscalingMode`; `UserGameSettings.UpscalingMode`, `Enum.UpscalingMode`): the render scale by name, as FSR and most games name it. Native 100%, Quality 67% (1.5× each way), Balanced 59% (1.7×), Performance 50% (2×), Ultra Performance 33% (3×, `UltraPerformance` in scripts). It isn't a setting of its own: picking one sets `render_scale`, and any other scale is Custom (`UpscalingMode::of_scale`, within half a percent). Setting Custom from a script leaves the scale as it is; nil goes back to the preset's. The render scale range was widened to 33%–200% (`RENDER_SCALE_RANGE`) for Ultra Performance. While dynamic resolution is on it moves the scale itself and the mode reads the fixed scale it would go back to.
- **Upscale sharpness** (`GraphicsSettings::upscale_sharpness`, 0 to 1; `UserGameSettings.UpscaleSharpness`): how much RCAS sharpens, mapped to its stops as FSR 2 maps its own sharpness (`stops = 2 − 2 × sharpness`). 0.9, 0.2 stops below the strongest, is FSR's default and what RCAS always used before. It reaches the shader through the upscale passes' own 16-byte uniform (`PostPasses::write_upscale`, binding 2 of `upscale_layout`), written each frame. It applies to both upscalers (after Temporal only the sharpen runs).
- **Where they are**: Settings > Graphics > Resolution in the editor (Upscaling, Upscaling mode, Render scale, Upscale sharpness, each with its cost tag; In use shows "Upscaled: FSR 1" or "Temporal" while the scale is below 100% or dynamic resolution is on), the built games' menu (Settings > Graphics: Upscaling mode and Upscaler rows, Dropdowns bound to the enums, `templates/shared/assets/prefabs/GameMenu.prefab.json`), LocalScripts (above), and the blocks' "set graphics *option* to" (Upscaler, UpscalingMode) and "set graphics *number* to" (UpscaleSharpness). All three are saved in the player's `graphics.json` like every override.

## Texture mip bias

Before, a texture drawn into a 50% scene picked the mips the scene's pixels called for, so at the window's size surfaces looked as soft as the scene's resolution however good the upscale (the limit [temporal.md](temporal.md) named). Now surface textures are sampled with a mip bias of `log2(scale)` (the mips the window's pixels would pick) and, under the temporal upscaler, `TEMPORAL_EXTRA_MIP_BIAS` (−0.5) more, since it sees each texel over several jittered frames (`render_types::texture_mip_bias`). It is 0 at 100% and above, so a full-size frame is unchanged.

- It travels in `Frame::noise.z` (`FrameUniform::noise[2]`, set per frame from the targets' sizes in `scene.rs`; camera reflection probe faces zero `noise`) and shader.wgsl's `mip_bias()`: colour, metalness, roughness, emissive, normal, occlusion, specular and detail maps use `textureSampleBias`. Terrain layers, read with explicit derivatives, scale them by `2^bias` (`fs_terrain`).
- Cut-out tests (`isotropic_sample`) and the metalness map's data channel that hair and cut-outs read (`data_texel`, `strand`) keep the scene's mips, so what is cut out, the prepass's depth that the scene pass tests equal against, and the shadow maps (which share those reads) don't change.
- `AXCENITY_MIP_BIAS_EXTRA=<number>` replaces the temporal extra and adds it to FSR 1's too, for measuring.

## Measurements

To come from a real GPU (the cloud machines have none, and the render tests run out of memory on the software one): picture error against a full-size frame and GPU time per mode, FSR 1 against Temporal, with and without the mip bias (`AXCENITY_NO_MIP_BIAS`).

## Tests

`render-types` `upscaling::tests` (modes and their scales, sharpness to stops, the mip bias, Automatic), `graphics::tests` (Temporal makes anti-aliasing TAA with a note), `render` `renderer::upscaling::tests` and `renderer/tests/upscaling.rs` (FSR 1 chosen with TAA upscales spatially; sharpness changes the sharpen; the mip bias brings a fine texture's detail back), `script` `user_settings_tests` (the three properties), `blocks` (every graphics choice runs), the editor's Graphics page row test.
