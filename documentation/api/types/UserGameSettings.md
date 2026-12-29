---
description: "This computer's graphics settings, from game:GetService(\"UserGameSettings\"), for a settings menu."
---

# UserGameSettings

This computer's graphics settings, from `game:GetService("UserGameSettings")`, for a settings menu. `GraphicsQuality` picks a preset, and each other field overrides one of its values; reading a field gives the value chosen (its override, or the preset's), and setting it to nil goes back to the preset's. Changing the preset keeps the overrides. Saved on this computer by the player (never in the game); in the editor's Play they start from the editor's Graphics settings and are put back at Stop. The GPU may draw less than was chosen: the player's log and the editor's Settings say why. ClientScripts only.

### Properties

#### GraphicsQuality

```luau
UserGameSettings.GraphicsQuality: EnumGraphicsQuality
```

The preset: Low, Medium, High or Ultra, or Automatic (High, or Low on a computer without a graphics card).

```lua
-- In a ClientScript: this player's own graphics.
local settings = game:GetService("UserGameSettings")
settings.GraphicsQuality = Enum.GraphicsQuality.High
settings.ShadowLOD = true
```

#### ShadowQuality

```luau
UserGameSettings.ShadowQuality: EnumShadowQuality
```

The sun's shadow map: Off, Low (1024² × 2 cascades), Medium (2048² × 2), High (2048² × 3) or Ultra (4096² × 4), and how many spot lights cast shadows (none up to Low, then 2, 4, 8) and point lights (none up to Low, then 1, 2, 4).

#### ShadowDistance

```luau
UserGameSettings.ShadowDistance: number
```

The farthest shadows reach, in units: a ceiling on `Lighting.ShadowDistance`.

#### PostProcessing

```luau
UserGameSettings.PostProcessing: boolean
```

False turns bloom and tone mapping off, whatever Lighting asks for.

#### RenderScale

```luau
UserGameSettings.RenderScale: number
```

The scene's size as a fraction of the window's, from 0.33 to 2 (kept within that; UpscalingMode names the usual ones). The UI is always drawn at the window's size.

#### DynamicResolutionFrameRate

```luau
UserGameSettings.DynamicResolutionFrameRate: number?
```

Dynamic resolution: a frame rate (20 to 360) the render scale moves to hold, between 50% and 100% unless the player's settings say otherwise, while the GPU is what holds frames back. nil turns it off (the default). Needs a GPU that can time its frames.

#### DynamicResolutionMinScale

```luau
UserGameSettings.DynamicResolutionMinScale: number
```

The lowest render scale dynamic resolution may drop to, from 0.35 to 2 in steps of 0.05 (0.5 unless set). Can only be set while dynamic resolution is on (DynamicResolutionFrameRate isn't nil); nil goes back to 0.5. It's never above DynamicResolutionMaxScale.

#### DynamicResolutionMaxScale

```luau
UserGameSettings.DynamicResolutionMaxScale: number
```

The highest render scale dynamic resolution may rise to, from 0.35 to 2 in steps of 0.05 (1 unless set). Can only be set while dynamic resolution is on (DynamicResolutionFrameRate isn't nil); nil goes back to 1.

#### TextureQuality

```luau
UserGameSettings.TextureQuality: EnumTextureQuality
```

How sharp surface textures are: Full, Half or Quarter of their width and height. Full also keeps them sharp where a surface is seen at a glancing angle (4× anisotropic filtering).

#### TextureBudget

```luau
UserGameSettings.TextureBudget: number
```

The most GPU memory textures may take, in megabytes (16 to 65536): over it, the least recently drawn surface textures lose their largest mips. Reads as the override or the preset's (256 at Low, 512 at Medium, 1024 at High, 2048 at Ultra); without an override a card with more memory may keep more. nil goes back to the preset's.

#### AntiAliasing

```luau
UserGameSettings.AntiAliasing: EnumAntiAliasing
```

How edges are smoothed: Off, FXAA, MSAA2, MSAA4 or TAA (each frame drawn a fraction of a pixel aside and blended with the frames before, following what moves: smooths edges and thin shapes, a little soft). No preset picks TAA.

#### AmbientOcclusion

```luau
UserGameSettings.AmbientOcclusion: EnumAmbientOcclusion
```

How corners and creases darken their ambient light: Off, Low or High.

#### ReflectionQuality

```luau
UserGameSettings.ReflectionQuality: EnumReflectionQuality
```

How the sky is reflected and lights surfaces: Low works its gradient out per pixel (no sky image), Medium, High and Ultra bake it into a 64², 128² or 256² cubemap.

#### ContactShadows

```luau
UserGameSettings.ContactShadows: boolean
```

Short shadows found on screen for the small gaps the shadow maps miss, such as under a part resting on the floor. On at High and Ultra.

#### ShadowLOD

```luau
UserGameSettings.ShadowLOD: boolean
```

Whether the farthest shadow cascade draws each caster at the level of detail its size in that map calls for, not the camera's, which saves time with many trees. On at every preset.

#### ScreenSpaceReflections

```luau
UserGameSettings.ScreenSpaceReflections: boolean
```

Whether smooth and wet surfaces reflect what's on the screen. On at High and Ultra.

#### CameraReflectionProbe

```luau
UserGameSettings.CameraReflectionProbe: boolean
```

Whether a reflection probe follows the camera, one face a frame, so a canopy or an eave darkens reflections where no ReflectionProbe's box is. Needs ReflectionQuality Medium or more. On at Ultra.

#### WetReflections

```luau
UserGameSettings.WetReflections: boolean
```

Whether wet weather turns on ScreenSpaceReflections and CameraReflectionProbe while surfaces are wet, so puddles and wet roofs mirror what stands around them instead of a bare sky. On at Medium.

#### RealtimeGI

```luau
UserGameSettings.RealtimeGI: boolean
```

Light probe volumes traced again a few probes each frame, so their bounced light follows a moving sun or changing lamps. Off at every preset, and off on a GPU without compute shaders.

#### ScreenSpaceGI

```luau
UserGameSettings.ScreenSpaceGI: boolean
```

Light bounced off what's on the screen near a surface, such as a red wall's glow on the floor beside it, gathered by ambient occlusion from the last frame's picture. Needs AmbientOcclusion. On at High and Ultra.

#### VolumetricFog

```luau
UserGameSettings.VolumetricFog: boolean
```

An Atmosphere's fog lit by the sun with its shadows (sun shafts) and by lamps. On at Ultra, and off on a GPU without compute shaders.

#### MasterVolume

```luau
UserGameSettings.MasterVolume: number
```

A multiplier on everything the game plays, from 0 (silent) to 1 (as mixed, the default). Unlike the graphics settings it's the game's: save slots keep it (as the SaveService setting `Audio/MasterVolume`), and the default audio settings UI has a slider for it.

#### MouseSensitivity

```luau
UserGameSettings.MouseSensitivity: number
```

How fast the mouse turns the built-in controllers' camera: 1 is the usual speed, from 0.1 to 10 (a number outside is brought in). nil sets it back to 1. Kept as the SaveService setting `Look/MouseSensitivity`, beside the rebinds, so save slots keep it.

#### GamepadLookSensitivity

```luau
UserGameSettings.GamepadLookSensitivity: number
```

How fast a controller's Look stick turns the built-in controllers' camera: 1 is the usual speed, from 0.1 to 10. nil sets it back to 1. Kept as the SaveService setting `Look/GamepadLookSensitivity`.

#### InvertLook

```luau
UserGameSettings.InvertLook: boolean
```

True swaps up and down when the mouse or a stick looks round with the built-in controllers' camera. Kept as the SaveService setting `Look/InvertLook`.

#### CameraMotion

```luau
UserGameSettings.CameraMotion: number
```

How much of a first-person controller's BodyCamera motion the player sees, from 0 (the camera holds still) to 1 (all of it, the usual). The game menu's Camera motion slider sets it, for players who feel sick. nil sets it back to 1. Kept as the SaveService setting `Look/CameraMotion`.

#### CloudQuality

```luau
UserGameSettings.CloudQuality: EnumCloudQuality
```

How Lighting's Clouds are drawn: Low as a flat sheet, Medium, High and Ultra looked through in 16, 32 or 64 steps (High and Ultra with fine detail and light traced toward the sun). Every quality casts the same shadows.

#### GrassDetail

```luau
UserGameSettings.GrassDetail: EnumGrassDetail
```

How far a Terrain's GrassLayers stay full before they thin out, and how far they're drawn: Low, Medium, High or Ultra, the preset's own by default. Higher hides the ground under far grass and costs more.

#### DepthOfField

```luau
UserGameSettings.DepthOfField: EnumDepthOfField
```

How a DepthOfFieldEffect blurs: Off, Low (16 samples per pixel) or High (32). Off at Low, Low at Medium, High above.

#### Vignette

```luau
UserGameSettings.Vignette: boolean
```

Whether a VignetteEffect is drawn. Off at Low, on above.

#### FilmGrain

```luau
UserGameSettings.FilmGrain: boolean
```

Whether a FilmGrainEffect is drawn. Off at Low, on above.

#### ChromaticAberration

```luau
UserGameSettings.ChromaticAberration: boolean
```

Whether a ChromaticAberrationEffect is drawn. Off at Low, on above.

#### Sharpen

```luau
UserGameSettings.Sharpen: boolean
```

Whether a SharpenEffect is drawn. Off at Low, on above.

#### SunRays

```luau
UserGameSettings.SunRays: boolean
```

Whether a SunRaysEffect is drawn. Off at Low, on above.

#### LensFlare

```luau
UserGameSettings.LensFlare: boolean
```

Whether a LensFlareEffect is drawn (it also needs bloom). Off at Low, on above.

#### MotionBlur

```luau
UserGameSettings.MotionBlur: EnumMotionBlur
```

How a MotionBlurEffect streaks what moves: Off, Low (8 samples per pixel) or High (16). Off at Low, Low at Medium, High above.

#### Upscaler

```luau
UserGameSettings.Upscaler: EnumUpscaler
```

How the scene is taken to the screen's size below 100% render scale: Automatic (Temporal with TAA, FSR1 otherwise), FSR1 (an edge-adaptive upscale and sharpen of the finished picture, the cheapest) or Temporal (TAA drawn at the screen's size, sharper; it makes anti-aliasing TAA). Automatic at every preset.

#### UpscalingMode

```luau
UserGameSettings.UpscalingMode: EnumUpscalingMode
```

The render scale by name: Native (100%), Quality (67%), Balanced (59%), Performance (50%) or UltraPerformance (33%). Setting one sets RenderScale; any other scale reads as Custom, and setting Custom leaves the scale as it is. Nil goes back to the preset's scale.

#### UpscaleSharpness

```luau
UserGameSettings.UpscaleSharpness: number
```

How much the upscale sharpens, 0 to 1 (1 the most). 0.9, FSR's default, at every preset. Nil goes back to it.

#### DisplayMode

```luau
UserGameSettings.DisplayMode: EnumDisplayMode
```

How the game's window shows: Windowed (a window with a title bar), Fullscreen (the whole screen, in the display's own mode where the system allows it) or Borderless (a borderless window filling the screen, so switching away is instant). The player applies a change at once and keeps it for this computer. Nil goes back to Windowed. Only where DisplayModeSupported.

#### DisplayModeSupported

```luau
UserGameSettings.DisplayModeSupported: boolean
```

Read only. Whether DisplayMode does anything here: true in a built game's player, false in the editor's Play, whose window the editor's Play button chooses.

#### XRActive

```luau
UserGameSettings.XRActive: boolean
```

Read only. Whether the game is being played in a VR headset. The XR settings below only do anything while it is; a settings menu shows them only then.

#### XRMoveMode

```luau
UserGameSettings.XRMoveMode: EnumXRMoveMode
```

How the move stick moves someone in a headset: Teleport (push the stick to point an arc at where to stand, turn it to choose the way to face, let go to be there; the default) or Smooth (walk on the stick). Like every XR setting it is the player's own: the player applies a change at once and keeps it for this computer, and nil goes back to the default.

#### XRTeleportStyle

```luau
UserGameSettings.XRTeleportStyle: EnumXRTeleportStyle
```

How a teleport arrives: Blink (the view fades out, and in again there; the default) or Dash (the view glides there fast).

#### XRTeleportReach

```luau
UserGameSettings.XRTeleportReach: number
```

How far a teleport reaches across the ground, in meters, kept within 2 to 20. 8 by default.

#### XRMoveDirection

```luau
UserGameSettings.XRMoveDirection: EnumXRMoveDirection
```

Which way forward on the stick walks in Smooth: Head (the way the player looks; the default) or Hand (the way the hand on the move stick points).

#### XRTurnMode

```luau
UserGameSettings.XRTurnMode: EnumXRTurnMode
```

How the turn stick turns the player: Snap (XRSnapAngle at a flick; the default) or Smooth (round at XRTurnSpeed while it's held).

#### XRSnapAngle

```luau
UserGameSettings.XRSnapAngle: number
```

A snap turn's angle in degrees, kept within 15 to 90. 45 by default.

#### XRTurnSpeed

```luau
UserGameSettings.XRTurnSpeed: number
```

A smooth turn's speed with the stick held over, in degrees a second, kept within 30 to 360. 120 by default.

#### XRVignette

```luau
UserGameSettings.XRVignette: EnumXRVignette
```

How far the edges of the view darken while the player walks on the stick, dashes or turns smoothly, which settles the stomach: Off, Light (the default) or Strong.

#### XRMoveHand

```luau
UserGameSettings.XRMoveHand: EnumXRHand
```

The hand whose stick moves the player: Left (the default) or Right, a left-handed player's choice. The other hand's stick turns them and its trigger clicks the game's UI first.

#### XRSeated

```luau
UserGameSettings.XRSeated: boolean
```

Whether the player plays sitting down: their eyes are lifted to where a standing character's are, and crouching for real doesn't crouch the character. False by default.

#### XRHandGuides

```luau
UserGameSettings.XRHandGuides: boolean
```

Whether a see-through hand beside each of the player's bare hands shows the gestures that hand can make (pinch to click, teleport, turn, the palm menu), each until it has been done three times. True by default; nil goes back to true.

#### HardwareRayTracing

```luau
UserGameSettings.HardwareRayTracing: boolean
```

Whether the GPU is opened with hardware ray tracing, which every RayTraced setting needs. Off unless the player or the game turned it on (a project can make it the default on GPUs that can, in Settings > This project). A change is saved at once but takes effect at the game's next start: compare with RayTracingActive to tell the player to restart. Nil goes back to the default.

#### RayTracingSupported

```luau
UserGameSettings.RayTracingSupported: boolean
```

Read only. Whether this GPU can trace rays in hardware, whether or not it was opened with them: offer HardwareRayTracing only where this is true.

#### RayTracingActive

```luau
UserGameSettings.RayTracingActive: boolean
```

Read only. Whether the GPU was opened with hardware ray tracing this run, so the RayTraced settings draw. False after HardwareRayTracing is turned on until the game starts again.

#### RayTracedShadows

```luau
UserGameSettings.RayTracedShadows: EnumRayTracedShadows
```

Hardware ray traced sun shadows: Off, Low (1 ray per pixel), Medium (2) or High (4). Off at every preset. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but the shadow maps are drawn. Lighting's ShadowSoftness still sets how soft they are.

#### RayTracedShadowResolution

```luau
UserGameSettings.RayTracedShadowResolution: EnumRayTracedShadowResolution
```

How many pixels ray traced sun shadows trace from: Half (one of each 2 × 2, about a quarter of the rays; every preset) or Full (sharper edges, much slower).

#### RayTracingDistance

```luau
UserGameSettings.RayTracingDistance: number
```

How far from the camera ray traced effects see, in units (50 to 5000): farther items are left out of the ray traced scene. 150 at Low, 250 at Medium, 400 at High, 800 at Ultra. nil goes back to the preset's.

#### RayTracedAmbientOcclusion

```luau
UserGameSettings.RayTracedAmbientOcclusion: EnumRayTracedAmbientOcclusion
```

Hardware ray traced ambient occlusion: Off, Low (2 rays per pixel), Medium (4) or High (8). Off at every preset. On, ambient occlusion is drawn even with AmbientOcclusion off, and things off screen darken corners too. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but only AmbientOcclusion's screen-space occlusion is drawn.

#### RayTracedGlobalIllumination

```luau
UserGameSettings.RayTracedGlobalIllumination: EnumRayTracedGlobalIllumination
```

Ray traced global illumination: Off, Low (128 light probes a frame, 64 rays each), Medium (256, 128 rays) or High (512, 256 rays); a quarter of them traced, the rest relit from what their rays last found. Off at every preset. On, light probes are traced with rays each frame, so bounced light follows the sun, lamps and moving parts: a grid that follows the camera (so no LightProbeVolume is needed) and the world's LightProbeVolumes. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, the rays are traced in software instead: slower (Low suits it), with leaves' holes guessed. Only a GPU without compute shaders keeps the bakes (or real-time GI, as set).

#### RayTracedReflections

```luau
UserGameSettings.RayTracedReflections: EnumRayTracedReflections
```

Hardware ray traced reflections on glossy surfaces: Off, Low (surfaces smoother than 0.15 roughness, traced at half size), Medium (smoother than 0.3) or High (smoother than 0.5). Off at every preset. On, a smooth part mirrors what's around it, even off the screen, fading into the reflection probes as it gets rougher; see-through parts, water and terrain keep the probes. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but only the reflection probes are used.

