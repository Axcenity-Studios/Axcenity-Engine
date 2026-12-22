---
title: Platform support
type: architecture
status: current
verified: 2026-12-01
verified_commit: 7f39371f
source: [Cargo.toml, crates/assets/src/lib.rs, crates/save/src/lib.rs, scripts/check-platform.sh, scripts/check-platform.ps1, scripts/check-targets.sh, .config/hakari.toml]
docs: [docs/research/cross-platform-expansion/README.md, docs/architecture/portability.md, docs/development-policy.md, docs/rendering/pipeline.md, docs/project/releases.md]
tags: [architecture, platforms]
---

# Platform support

| Platform | Status | Verified on changes? |
|---|---|---|
| Windows (x86-64) | **Primary** | Yes: `scripts\check-platform.ps1` |
| Linux (x86-64) | **Primary** | Yes: `scripts/check-platform.sh`, including the server with no display |
| macOS | Secondary: builds and ships in releases | Not required |
| Android | **In progress** (AXP2, started 2026-12-22): `crates/player-mobile` hosts the player in a NativeActivity app with the game in the APK, and `scripts/android/build-apk.sh` builds, installs and runs it (`docs/architecture/portability.md`, "Android"). APK built with NDK r29; not yet run on a phone | `scripts/check-targets.sh` (`cargo check`), `build-apk.sh` |
| iOS / iPadOS | **In progress** (AXP6, started 2026-12-22): `crates/player-mobile`'s `axcenity-ios` program hosts the player with the game in the app bundle, and `scripts/ios/build-app.sh` builds, signs, installs and runs it in the Simulator or on a phone (`docs/architecture/portability.md`, "iOS"). Type-checked in the cloud; not yet built on a Mac or run | `scripts/check-targets.sh` (`cargo check`), `build-app.sh` |
| PC VR (OpenXR) | **In progress** (VR play, `docs/research/vr-play/README.md`): `axcenity-player --vr` shows a game's scene in the headset through the system's OpenXR runtime, on Vulkan (VR1; checked on Monado's simulated headset, first on a Quest 3 through WiVRn on Fedora). In a game with a character the wearer is that character and sees their hands (VR3); the controllers are the game's gamepad, so the input map's gamepad bindings work (VR4). The wearer moves by teleport (an arc from the hand, a marker with the way to face) or smoothly on the stick, and turns in snaps or smoothly, with a comfort vignette (VR5). The game's screen UI stands on a panel in front of them, pointed at and clicked with a controller, and the game menu's VR page changes how they move (VR6). The editor's Play ▸ VR Headset plays the open project in the headset, in-process, with the Scene View mirroring it (VR7). A project's VR Headset setting (Off, Optional, Required) has its built game start in the headset, the same program as on a monitor; on Linux an installed runtime that isn't set as active (WiVRn as a Flatpak) is found for the run; a Windows game needs `openxr_loader.dll` beside it, which Build Game copies when it has it (VR8; checked with a built Linux game on Monado's simulated headset). Scripts have `XRService` (the head's and hands' Transforms, the move and turn types, `Vibrate`, `Teleported`), and New Project's VR Starter template is made with it and starts as VR Headset: Optional (VR9). All nine phases are built; none has run on a real headset yet | — |
| Standalone VR | **Not supported**; planned as AXP5, after the Android port | — |
| Web | **Deferred**; Luau native code has no wasm path | — |

Minimum and recommended hardware for users (processor, memory, GPU, network, storage, ray tracing) is the user page `documentation/reference/system-requirements.md`; update it when a platform, a GPU requirement or a port changes.

Decision and revisit point: [ADR-0011](Architecture-Decisions/ADR-0011-Desktop-First-Local-Verification.md) and `docs/development-policy.md#platforms`.

## Where platform differences live

There is no platform abstraction layer of the engine's own. Each concern goes through one library or one module:

| Concern | Through | Per-OS detail |
|---|---|---|
| Window and input | `winit` 0.30 (player), eframe (editor) | Wayland and X11 both on in eframe |
| GPU | `wgpu` 30 | DirectX 12 or Vulkan on Windows, Vulkan on Linux, Metal on macOS. "Avoid features that aren't available on all three" (`docs/rendering/pipeline.md`); optional features are read as `Capabilities` and lowered with a note ([ADR-0013](Architecture-Decisions/ADR-0013-Look-Versus-Cost-Settings.md)) |
| Texture compression | BC7/BC5 (`TEXTURE_COMPRESSION_BC`) | Every desktop GPU and lavapipe; falls back to RGBA8 where missing, as on the `small_gpu` test profile. ASTC/ETC2 not needed while mobile is deferred |
| Game controllers | `gilrs` 0.11 | Windows.Gaming.Input, IOKit, evdev via libudev (`libudev-dev` to build on Linux) |
| File watching | `notify` 8 | inotify, FSEvents, ReadDirectoryChangesW, with a polling fallback where the OS can't watch (a missing folder is watched for from the folder above, not polled) |
| Dialogs | `rfd` 0.17 | Desktop portal on Linux |
| Editor menus | egui in the header; `muda` 0.21 on macOS | macOS uses the system menu bar (`app/native_menu.rs`, `docs/editor/shell.md`); Windows and Linux draw the menus in the window's own title bar |
| Audio | `kira` 0.12 over `cpal` | ALSA on Linux |
| Game file access | `assets` only (`safe_path`) | Never `std::fs` in gameplay code, so other platforms stay possible |
| Save files | `save::game_folder` | The player's data folder per OS; the one exception to "files through `assets`" |
| Script native code | `mlua` `luau-jit`, turned on by `script` for desktop targets only | x86-64 and AArch64 desktops; elsewhere, on iOS (App Store rules) and on Android (an error in native code can't unwind there, so it ended the app), scripts stay interpreted |
| App folders (data, cache, temp) | `platform` | `%APPDATA%`/`%LOCALAPPDATA%`, `~/Library`, XDG on desktop; an Android or iOS host sets them (`set_host_folders`). Saves, logs, the pipeline cache and the unpacked game read them |
| Window surface | `Renderer::release_surface`/`attach_surface` | Android and iOS take it away in the background; the player lets go in winit's `suspended` and takes the new one in `resumed` (AXP1-D) |
| GPU floor | `adapters::small_gpu` (WebGPU's default limits, compute, no optional features) | Vulkan 1.1 on Android, Metal on iOS, no GLES (D4); every shader is checked against it (`renderer/tests/gpu_limits.rs`, AXP1-F) |
| Texture cooking | `intel_tex_2` prebuilt ISPC kernels | Windows, Linux, macOS on x86-64 and arm64; editor only |

## Cross-platform expansion (AXP)

Paul's initiative of 2026-11-30 ([ADR-0056](Architecture-Decisions/ADR-0056-The-Player-Is-A-Library-Each-Platform-Hosts.md)) takes the engine to Android, iOS and iPadOS, PC VR and standalone VR with one codebase. The assessment and plan are `docs/research/cross-platform-expansion/` (README, assessment, phases). What it measured on `e6460e1d`, with no device:

- The test runner, server and bots build for **ARM64 Linux** and run there under emulation: game tests pass, S10k runs, x86-64 bots play on an ARM64 server with no losses or corrections.
- The player **type-checks for iOS** with no change, and the player and server **for Android** once winit's `android-native-activity` feature is on (without it `android-activity` refuses to build).
- Runtime OS-specific code is in seven places (save and pipeline-cache folders, the game file's location and unpack folder, video memory, the DirectX 12 preference, the gateway lookup, Unix file modes). Android has no save folder today (no `HOME`/`XDG_DATA_HOME`), and the player has no `suspended` handling.
- Every runtime dependency (winit, wgpu, cpal/kira, mlua, rapier, renet) has Android and iOS code paths; gilrs compiles to a do-nothing backend. The scene's bind group layouts use wgpu's default 8 storage buffers per stage, and skinning runs only in compute, so GLES is not a practical target.

AXP1 (approved 2026-11-30; #560, #561, #562, #563, #578, #580 and this docs change) laid the foundations, each defaulting to what the desktop always did: the target compile gate, the `platform` crate's app folders, the player as a library (`run(Launch)`, a game from bytes), surface release and re-attach for suspend and resume, a headset eye's view (roll and off-centre angles), and the small-GPU profile with a per-shader resource table (`docs/research/cross-platform-expansion/gpu-resources.md`: the lit fragment shaders read 6 to 8 storage buffers, over wgpu's downlevel 4). Behavior: `docs/architecture/portability.md`. Devices (D6, 2026-12-01): owned for testing, a Pixel 10 Pro XL, an iPhone 15 Pro Max and a Meta Quest 3; proposed as the performance floor, a Galaxy A52s 5G, an iPhone 13, an iPad 10th generation, a Valve Index and a Meta Quest 2; the matrix is in `docs/research/cross-platform-expansion/README.md`. Still open: desktop baselines for Windows and the MacBook (B0), and the hand checks listed in each PR.

## Known platform issues

- **AMD, Vulkan, Windows: the sky clear isn't sRGB-encoded** through an sRGB view while shaded pixels are, so the sky can differ by machine (`docs/rendering/pipeline.md`, "Known issue"). See [Known limitations](../Roadmap/Known-Limitations.md).
- GPU tests share one GPU; nextest runs at most 8 of them at once or wgpu times out (`.config/nextest.toml`).
- Machine-specific observations (VRR flicker on an OLED display, CCD pinning on the 9950X3D) are in [Hardware notes](../Performance/Hardware-Notes.md).

## Checking a platform

`scripts/check-platform.sh` / `check-platform.ps1` run build, the "player has no editor code" check, clippy, every test, doc tests, `axcenity-test crates/samples/projects/character` and the dedicated server with no display, and save a summary to `target/platform-check-<os>.txt`. Packages and Build Game per OS: `python3 scripts/check-packages.py`. Android (NativeActivity), iOS (no Luau code generator) and ARM64 Linux: `scripts/check-targets.sh` / `check-targets.ps1` type-check the player and server for each target whose toolchain is installed and skip the rest (`docs/architecture/portability.md`, "Other targets"). See [Build and run](../Getting-Started/Build-and-Run.md).
