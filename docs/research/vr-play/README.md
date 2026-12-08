# VR play

Games played in a VR headset: playtested from the editor and built to run in VR, with two built-in ways to move (teleport, and smooth movement on the stick). Paul asked for it on 2026-12-08 and approved the plan and its recommended decisions the same day (project thread "Make games playable in VR"; plan doc on claude.ai). The feel is meant to be familiar from PC VR games; names, assets and layouts are the engine's own.

This is phase XR5 of [Axcenity XR](../xr/README.md) and AXP4 of the [cross-platform program](../cross-platform-expansion/phases.md), split into nine PRs.

## How it's built

```
headset ─ runtime on the PC (WiVRn, SteamVR, Link) ─ OpenXR
   ├─ render::headset   opens the graphics device the runtime asks for, starts the session on it,
   │                    wraps each eye's swapchain pictures (the one new place allowed `unsafe`)
   ├─ xr::openxr::play  the play session: frame timing, eye poses, swapchains (no renderer)
   └─ player::vr        joins them: places the room in the world, draws both eyes each frame
```

- A headset's runtime only shows pictures drawn on a graphics device it helped make (`XR_KHR_vulkan_enable2`), so the renderer's device is opened through OpenXR: `render::headset::open` hands the runtime the Vulkan extensions and features wgpu wants, takes the instance and device the runtime makes back, and wraps them as an ordinary `wgpu::Device` through wgpu-hal. Everything after that is the same renderer. Vulkan on Windows too for now (decision D5 of the cross-platform program).
- `render` doesn't depend on `xr`, and `xr` on no renderer crate: `Renderer::on_headset` takes the host's `openxr::Instance` and gives back the session's parts (`HeadsetLink`), which `xr::openxr::PlayHeadset::start` turns into a `PlaySession`. `player::vr` passes the values between them.
- `PlaySession::begin_frame` waits until the runtime wants the next frame (this paces the game at the headset's rate, so a headset's frames don't wait for the window's display), then says where each eye will be when it is shown. `Renderer::render_eyes` draws the frame's draw list once an eye, from that eye's place with its own off-centre projection (`EyeView`, on AXP1-E's `View`), and copies the left eye into the window (`mirror.wgsl`, cut to fill it).
- World scale: one metre in the room is `STUDS_PER_METRE` (about 2.86) units, the scale at which the default humanoid is 1.75 m tall. Its eyes are 1.63 m up.
- One OpenXR session runs at a time in a process: the Mocap view's headset must be let go before a game plays in VR (VR7).

## Phases

Each is its own PR, opened in this order.

| Phase | Builds | Done when |
| --- | --- | --- |
| VR1 | The scene in the headset: `axcenity-player --vr`, the device through OpenXR, both eyes drawn, the window mirroring the left eye | `part` shows in the Quest 3 on Fedora (WiVRn) with head tracking at the world's scale |
| VR2 | Stereo proper: what doesn't depend on the eye done once a frame, not once an eye (the shadow maps, exposure, probes, the frame's count); a stereo test; the headset's settings as its preset. Then, sized by what the Quest measures: culling and posing shared too, and history for each eye, so temporal anti-aliasing and screen-space effects can come back | Both eyes match a mono render from each eye's camera; `part` and the Third Person template miss fewer than 1% of frames over 5 minutes |
| VR3 | The player rig: the room follows the character's body, with the wearer's hands (hand tracking or controllers) | Walking in the room moves the character; hands show where the wearer's are |
| VR4 | Input: OpenXR actions made from the input map, controller poses, haptics | A template's actions work from controllers with no script changes |
| VR5 | Movement: Teleport (an arc, with the way to face chosen on the stick; blink or dash) and Smooth (head or hand directed); snap or smooth turning; a comfort vignette; left-handed swap | Both move types work in the template and can be switched while playing |
| VR6 | Game UI in VR: screen UI on a floating panel, a pointer, the game menu's VR page | The game menu can be opened and used in the headset |
| VR7 | The editor: Play ▸ VR Headset | A project is playtested in the headset from the editor and stops cleanly |
| VR8 | Build Game: a project's VR setting (Off, Optional, Required), `--vr` and `--no-vr` | A built game starts in the headset |
| VR9 | Scripts: `XRService`, and a VR Starter template | The template is made with the documented API only |

## Decisions (approved 2026-12-08)

| # | Decision |
| --- | --- |
| VD1 | The editor's Play in VR runs in the editor's process, on a second graphics device made for the headset (the editor's own device exists before any headset is known) |
| VD2 | New games start on Teleport with 45° snap turning; Smooth is one setting away |
| VD3 | Hands only at first (no arms or body drawn for the wearer) |
| VD4 | `unsafe` allowed in one more module, `crates/render/src/headset.rs`, for the OpenXR and Vulkan handles the device is made from |

## Where it stands

**VR1** (2026-12-08): `axcenity-player --vr <game>` plays in the headset on Windows and Linux.

- The room is placed under the game's own camera: the wearer starts where the game's camera is, standing on the ground 1.63 m below it and facing the way it faces, and whatever moves that camera (the fly camera's keys, a character) carries the room along. Walking and looking in the room moves the eyes from there. The rig that follows the character's body is VR3.
- Drawn as `GraphicsSettings::for_headset` makes the settings: until each eye has its own history (VR2), temporal anti-aliasing (MSAA 4× in its place), motion blur, screen-space reflections and bounce light, and ray tracing are off; a headset has no lens, so depth of field, vignette, film grain, chromatic aberration and lens flares stay off. Dynamic resolution doesn't steer.
- Each eye is a whole draw of the frame (shadows and posing included), so a frame costs about twice a flat one. VR2 shares what doesn't depend on the eye.

**VR2, first part** (2026-12-08): a headset's frame is two draws that know of each other (`EyeTurn` in `renderer/types.rs`, set by `ScenePipeline::draw_eyes`).

- The second eye draws no shadow maps. It reads the sun's cascades as the first eye fitted and drew them a moment ago (the same kept-cascade path far cascades take turns through), and keeps every lamp's layer when it plans the same lamp views in the same order (two eyes can rank lamps at equal distances differently; then it draws its own).
- Both eyes are shown at one exposure: the first eye's is eased and metered, the second takes it as it is. Two eyes at two exposures is hard to look at.
- The frame's count goes up once, so far cascades' turns, level-of-detail fades and what's forgotten after so many frames keep their pace; the camera's reflection probe and real-time GI's probes are traced once.
- Still done once an eye: culling, planning and uploading the draws, posing animated meshes (the same result twice), GPU particles' sort (each eye's own order; their step moves only once), the prepass, the scene and post-processing.
- `renderer/tests/stereo.rs`: each eye of a frame equals a frame drawn alone by a camera standing at that eye (the first to the last bit; the second too here, and within a texel at a shadow's edge in general), the eyes differ from each other, and the second eye's draw counts no shadow casters or lamp faces.
- The headset's preset is `GraphicsSettings::for_headset` over the player's own settings: MSAA 4× and no effect that needs last frame's picture. Whether each eye gets its own history (for temporal anti-aliasing, screen-space reflections and bounce light) and whether culling and posing are shared waits for the Quest's frame times: both are large changes to `ScenePipeline::draw`, worth making once measured.
- Screen UI (ScreenGuis, the game menu, the splash) isn't drawn in the headset or the mirror yet (VR6). Keys and the mouse still play the game through the window.
- Checked on Monado's simulated headset in the cloud (lavapipe): the device opens through the runtime, the session gets focus, both eyes show `part` and the window mirrors the left. Not yet checked on the Quest.
- `RUST_LOG=axcenity_player::vr=debug` logs the frames a second reaching the headset every five seconds.

## Testing without a headset

As for [Axcenity XR](../xr/README.md): Ubuntu's `libopenxr-loader1 libopenxr1-monado monado-service mesa-vulkan-drivers xvfb`, then on a virtual display `sleep 900 | XDG_RUNTIME_DIR=/tmp/xdg SIMULATED_ENABLE=1 monado-service` and, with the same `XDG_RUNTIME_DIR` and display, `axcenity-player --vr crates/samples/projects/part`. Monado's own window shows both eyes. A debug build on lavapipe takes minutes to its first frame.

On Fedora with WiVRn as a Flatpak there is no active runtime file, so name it: `XR_RUNTIME_JSON=/var/lib/flatpak/app/io.github.wivrn.wivrn/current/active/files/share/openxr/1/openxr_wivrn.json`. WiVRn answers only once the headset has connected; the window stays up meanwhile and closes normally.

## Not in the plan

- Standalone Quest (the game running on the headset itself): needs the Android port (AXP2), then AXP5.
- Windows runs (Meta Horizon Link, SteamVR): the code is the same, but they wait for a Windows PC with a real graphics card.
- Grabbing and throwing, a drawn body, moving with bare hands.
