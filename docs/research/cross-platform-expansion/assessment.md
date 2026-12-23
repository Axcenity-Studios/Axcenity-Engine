# AXP0: cross-platform architecture assessment

Paul's brief of 2026-11-30 ("Axcenity Engine — Cross-Platform Expansion Initiative") asked for an assessment of the repository before any change toward Android, iOS and iPadOS, PC VR and standalone VR. This file is that assessment. The phase plan built on it is [phases.md](phases.md); the summary, decisions and progress are in [README.md](README.md).

**Evidence rule.** Everything below is read from the repository at `main` `e6460e1d` (2026-11-30, after PR #540), from the sources of the exact crate versions in `Cargo.lock`, or from commands run for this assessment (section 12). Where a claim rests on a third-party document or on hardware nobody has tested, it is marked **[check]**. Nothing here says a platform works: no Android, iOS or XR device was used.

## 1. Readiness at a glance

Status codes: **Exists** (works today, keep it), **Modify** (exists, needs a change), **New** (must be built).

| Area | Android | iOS / iPadOS | PC VR (OpenXR) | Standalone VR (Quest class) |
|---|---|---|---|---|
| Runtime code compiles for the target | Modify: `cargo check` of the player and server passes once winit's `android-native-activity` feature is on (section 12) | Exists: `cargo check` of the player passes with no change (section 12) | Exists (desktop) | Same as Android |
| Editor/runtime split (only the player ships) | Exists | Exists | Exists | Exists |
| Program entry point | New: `cdylib` + `android_main` | New: `staticlib` + Xcode wrapper | Modify: an XR loop beside the window loop | New: as Android plus the XR loop |
| App lifecycle (suspend, resume, surface loss) | New | New | Modify (session states) | New |
| Graphics backend | Exists in wgpu (Vulkan) **[check on device]** | Exists in wgpu (Metal) **[check on device]** | Modify: render into OpenXR swapchains | Modify: as PC VR, on Vulkan |
| Stereo camera (per-eye pose, asymmetric frustum, roll) | — | — | New: `Camera` has no roll and a symmetric frustum | New |
| Mobile graphics preset and budgets | New | New | — | New |
| Mobile texture formats (ASTC/ETC2) | New (the encoder is already a dependency) | New | — | New |
| Touch input | Modify: touches already reach scripts; no on-screen controls | Modify | — | — |
| XR input (poses, actions) | — | — | New | New |
| File access to the packed game | Modify: the game is read with `std::fs` from beside the executable | Modify | Exists | Modify |
| Save/cache/temp folders | Modify: no Android branch | Modify: iOS falls into the Linux branch | Exists | Modify |
| Audio | Exists in cpal 0.18 (AAudio) **[check on device]** | Exists in cpal (CoreAudio) **[check]** | Exists | Exists in cpal **[check]** |
| Luau scripting | Exists: Luau codegen supports AArch64 | Modify: JIT forbidden, codegen must be off for this target | Exists | Exists |
| Physics, navigation, animation | Exists (pure Rust; ran on ARM64 Linux, section 12) | Exists | Exists | Exists |
| Networking and dedicated server | Exists (UDP via std; relay for CGNAT) | Modify: LAN discovery needs Apple's multicast entitlement | Exists | Exists |
| Packaging, signing, export from the editor | New | New | Modify (desktop package + XR manifest) | New |
| Automated checks for the target | New (local script) | New | New | New |
| Device benchmarks | New: no reference device yet | New | New | New |

**Overall:** the engine is in better shape for this than most of its size. The runtime crates hold almost no OS-specific code (section 3.2), the player never links the editor, the renderer already lowers itself to what a GPU offers, and every third-party runtime dependency already has Android and iOS code paths. What is missing is the *shell* around the runtime on each new OS (entry point, lifecycle, folders, packaging) and the *content and camera* work that mobile GPUs and headsets need (texture formats, a mobile preset, stereo views). Nothing found needs a rewrite of a working system.

## 2. What this builds on

This is not the first look at these targets. It extends, and where they disagree corrects, three existing records:

| Record | What it says | Status after this assessment |
|---|---|---|
| [research/platform-expansion.md](../platform-expansion.md) (R20) | Research only: Android first, iOS after, PC VR through OpenXR as a desktop add-on, consoles impossible without a program, web later | Agrees. This file replaces its many **[check]** marks with repository evidence where it could |
| `docs/plans/axcenity-engine-unified.md`, Milestone 20 (Phases 82–88) | A full mobile plan with acceptance criteria: one player library in three shapes, NativeActivity, Vulkan/Metal, no JIT, ASTC, touch controls, export, store builds. **Deferred** by the development policy | Its decisions hold, with two corrections (below). AXP2, AXP3, AXP6 and AXP7 absorb its phases (mapping in [phases.md](phases.md#how-axp-maps-onto-milestone-20)) |
| [development-policy.md](../../development-policy.md) | Desktop first; mobile and web deferred; desktop wins any conflict; "revisit once the desktop engine is reliable" | Paul's AXP brief is that revisit. AXP2 onward needs the policy's Platforms section changed (decision D1); AXP1 fits the policy as written (rule 4, cheap extension points that add no second code path to test) |

**Two corrections to Milestone 20:**

1. *"The workspace already builds `mlua` with only the `luau` feature, so [no JIT on iOS] changes nothing on the desktop."* No longer true: since roadmap L3 the workspace builds `mlua` with `features = ["luau", "luau-jit"]` (`Cargo.toml`, `mlua` entry). iOS needs the feature gated by target (section 4.6).
2. *"`gilrs` has no Android or iOS backend."* Still true for gilrs 0.11 (`gilrs-core` 0.6.8 `src/platform/mod.rs`: Linux, macOS, Windows and wasm, otherwise a do-nothing `default` backend). It compiles on both, so it does not need to be left out of mobile builds; controllers on mobile simply report nothing until a backend exists.

## 3. Architecture

### 3.1 Editor and runtime are already separate

The crate graph is drawn in [wiki/Architecture/System-Dependencies.md](../../../wiki/Architecture/System-Dependencies.md). What matters here:

- **Only `player` (and on a server, `server`) has to run on a new target.** `player` depends on `core, assets, anim, audio, character, gameplay, nav, net, physics, project, release, render, save, scene, script, sim, steam, ui, perf-report` (`crates/player/Cargo.toml`). It never depends on `editor`, `egui`, `blocks`, `cook`, `convert`, `mcp` or `toolbox`; `scripts/check-platform.sh` fails the build if it does.
- **The renderer consumes only draw data** ([ADR-0003](../../../wiki/Architecture/Architecture-Decisions/ADR-0003-Renderer-Consumes-Only-Draw-Data.md)): no Instances, scripts or winit in `render`. A stereo or mobile renderer change stays inside `render` and `render-types`.
- **The dedicated server links no GPU, audio or window crates** (M8, `.config/hakari.toml` excludes `winit` and `wgpu*`), so it is already a clean headless target for any architecture.
- **The editor stays on the desktop.** Milestone 20's decision ("only the player goes to mobile") holds for VR too: projects are made in the desktop editor and exported.

### 3.2 OS-specific code is small and in known places

A search for `cfg(target_os …)`, `cfg(windows)`, `cfg(unix)` and `cfg!(…)` outside tests finds them in these runtime files only:

| File | What differs per OS | Android / iOS effect |
|---|---|---|
| `crates/save/src/lib.rs` `saves_folder` | `%APPDATA%`, `~/Library/Application Support`, else `$XDG_DATA_HOME` or `$HOME/.local/share` | **Android: no saves** (neither `XDG_DATA_HOME` nor `HOME` is set for an app, so it returns `None`). **iOS: a wrong but writable folder** (`$HOME/.local/share` inside the sandbox; Apple expects `Library/Application Support`) |
| `crates/render/src/pipeline_cache.rs` `folder` | The same pattern for the pipeline cache | Android: no disk pipeline cache, so every launch compiles every pipeline |
| `crates/render/src/video_memory.rs` | Card memory from the Windows registry or Linux sysfs | Other OSes return `None`, budgets fall back to the preset (correct behaviour; mobile memory is shared and needs its own rule, section 4.4) |
| `crates/render/src/adapters.rs` | DirectX 12 preferred on Windows | Vulkan/Metal elsewhere, as wanted |
| `crates/net/src/port_map/mod.rs` | Default gateway per OS, with a fallback for other OSes | Compiles; uses the fallback guess |
| `crates/net/src/secure.rs` | File permissions on Unix | Applies on Android and iOS too |
| `crates/player/src/main.rs` | Finds `game.axgame` beside the executable or in a macOS bundle's `Resources`, unpacks it to `std::env::temp_dir()` | **Android: neither works** (the game would be inside the APK, read through the asset manager; `temp_dir()` is `/data/local/tmp`, not writable by apps). iOS: works with the bundle path, but the temp folder should be the app's own |

The editor has 13 such sites, `updater` 6, `usage` 5, `release` 4, `collab` 3: all desktop-only crates. There is **no platform abstraction layer of the engine's own** ([Platform-Support](../../../wiki/Architecture/Platform-Support.md)); each concern goes through one library. That remains the right shape: AXP1 adds one small module for the few things no library covers (folders, the game's bytes, lifecycle), not a general platform layer.

### 3.3 Program entry and lifecycle

- `crates/player/src/main.rs` is a binary with `fn main`. Android needs a `cdylib` exporting `android_main(AndroidApp)` (winit 0.30 with `android-activity` 0.6.1, already in the Android dependency tree); iOS needs a `staticlib` an Xcode project links. Milestone 20 already decided "one player library, three shapes".
- `crates/player/src/window.rs` implements `ApplicationHandler::resumed` once ("if self.window.is_some() { return; }") and has **no `suspended`**. On Android the native window, and with it the wgpu surface, is destroyed on every trip to the background and must be rebuilt on return. `Renderer` (`crates/render/src/renderer.rs`) owns the surface and the scene pipelines together, created in one `Renderer::new`; there is no way to replace only the surface while keeping the device, pipelines and uploaded resources.
- The loop already handles a hidden window well (ADR-0052: hidden frames are stepped 30 times a second, never `ControlFlow::Poll`), which is the behaviour a backgrounded mobile game should *not* have: on mobile, simulation and audio should pause (Milestone 20 Phase 84).

### 3.4 Threads

The runtime uses `rayon` (frame planning, `render/src/renderer/parallel.rs`), rapier's parallel feature in its own pool of at most 12 threads (`physics/src/threads.rs`), and named `std::thread`s for asset loading, background uploads, terrain, CSG, the pipeline cache writer and networking side tasks (15 spawn sites in runtime crates). All of these exist on Android and iOS. Mobile CPUs mix fast and slow cores; pool sizes that assume "all logical CPUs are equal" should be capped from the platform layer (a measured AXP3 item, not a blocker).

### 3.5 Memory and GPU resources

- GPU allocation is wgpu's (wgpu-hal with `gpu-allocator` 0.28 on Vulkan and DirectX 12, Metal's own on Apple). The engine adds budgets on top: texture and mesh budgets per preset, raised from the card's reported memory where known (`render-types/src/graphics.rs` `texture_budget_on`), and least-recently-drawn eviction ([ADR-0051](../../../wiki/Architecture/Architecture-Decisions/ADR-0051-A-Renderer-That-Shows-A-World-Keeps-Undrawn-Meshes-And-Textures-Within-Memory-Budgets.md)).
- On a phone the GPU shares the system memory and the OS kills a process that uses too much. The Low preset's 256 MB texture and 128 MB mesh budgets are a reasonable start; a mobile rule needs the device's memory class and a low-memory callback (both from the platform layer). There is no low-memory handling today.
- Cooked textures without GPU BC support are decoded to RGBA8 on the CPU (`assets/src/cooked.rs`, `texture2ddecoder`), which costs 4× the memory of BC7 and is the main mobile memory risk (section 4.3).

## 4. Rendering

### 4.1 What the renderer asks of a GPU

`Renderer::new` (`crates/render/src/renderer.rs`) opens the device with **no required features**: `TEXTURE_COMPRESSION_BC`, `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_PASSES` are requested only where the adapter has them, ray queries only when the setting asks and the adapter has them (`adapters::with_ray_queries`), the pipeline cache only on Vulkan. Limits are `wgpu::Limits::default()` (the WebGPU defaults). That is good news: nothing in the device request excludes mobile GPUs.

What the shaders need, read from `crates/render/src/*.wgsl` and `crates/render/CLAUDE.md`:

| Need | Where | Mobile concern |
|---|---|---|
| 8 storage buffers in one shader stage | The scene shader's frame bind group: `lights`, `tile_lights`, `light_probes`, `ray_shadow_mask`, `ray_reflections`, `weather_field` (lighting.wgsl), `posed_corners`, `foliage_corners` (shader.wgsl) | Exactly the default limit of 8. A GPU reporting fewer can't build the scene pipeline at all **[check the reference devices' `maxPerStageDescriptorStorageBuffers`]** |
| Storage buffers read in the **vertex** stage | `posed_corners`, `foliage_corners` | Fine on Vulkan and Metal; rules out GLES 3.0 |
| Compute shaders | Skinning and morphs (`posing.wgsl`, the only animation path), grass placement, GPU particles, volumetric fog, real-time GI, cloud tracing, auto exposure | Vulkan 1.1 and Metal have compute. Skinning has **no CPU fallback**, so a device without compute could not animate characters: GLES is not a practical target |
| 16 sampled textures per stage, 16 vertex attributes | The item shader uses all of both (`crates/render/CLAUDE.md`) | At the WebGPU default; mobile Vulkan reports at least this **[check]** |
| Cube map arrays | `probe_maps: texture_cube_array` (lighting.wgsl) | Vulkan `imageCubeArray` is optional on some older mobile GPUs **[check]** |
| HDR targets | `Rgba16Float` scene, `Rg16Float`/`R16Float` helpers, `Depth32Float` | Renderable and blendable on Vulkan and Metal; bandwidth-heavy on tiled GPUs |
| 32-bit float textures | `Rgba32Float` colour-grading LUT (`renderer/grading.rs`), `Rg32Float` grass ground (`renderer/grass.rs`) | Sampled, not rendered to; memory and bandwidth only |
| BC7/BC5 | Cooked textures | Absent on almost every mobile GPU: falls back to CPU decode (section 4.3) |

Recommendation (decision D4): **Android on Vulkan 1.1 only, iOS on Metal only, no GLES fallback.** A GLES path would need CPU skinning, CPU particles and a second shader family, which is exactly the duplication the brief forbids. Milestone 20 already set Android 10 (API 29) with Vulkan 1.1 as the floor.

### 4.2 Graphics settings already scale down

`GraphicsSettings` and `Capabilities` (plain data in `render-types`, [ADR-0013](../../../wiki/Architecture/Architecture-Decisions/ADR-0013-Look-Versus-Cost-Settings.md)) turn off what a GPU can't do and leave a note. The Low preset (`docs/rendering/settings.md`) is already close to a mobile starting point: 75% render scale, no post-processing, two 1024² shadow cascades, no AO, no SSR, no volumetrics, quarter textures, 256 MB texture budget. A **Mobile** preset (Milestone 20 Phase 85) is another row in that table, not another renderer. Tile-based GPUs pay most for full-screen passes and render-target bandwidth; which passes to drop is to be measured on the reference devices, not guessed (AXP3).

### 4.3 Textures and asset portability

- Cooked textures are `.axtex` files with a `CookedFormat` enum of `Bc7 = 1` and `Bc5 = 2` (`assets/src/cooked.rs`). The id leaves room for ASTC and ETC2 entries without a format break.
- The encoder `intel_tex_2` 0.5, already a workspace dependency used only by the editor's `cook` crate, has `astc` and `etc1` modules (`intel_tex_2-0.5.0/src/lib.rs`), so ASTC cooking needs **no new dependency** **[check its ASTC block sizes and quality]**. The fallback decoder `texture2ddecoder` also decodes ASTC and ETC2.
- Build profiles (R13) already choose what a build contains; the texture format becomes a field of the target, chosen at Build Game. Desktop builds keep BC7.
- Models (glTF, cooked models), audio (symphonia: MP3, Ogg Vorbis, FLAC, WAV) and fonts (built-in, glyphon) are pure Rust and platform-neutral. FBX and USD conversion happen in the editor only.

### 4.4 Shaders and pipelines

Shaders are WGSL, translated by naga at run time to SPIR-V (Vulkan), MSL (Metal) or HLSL/DXIL (DirectX 12). Custom material shaders (`surface_shaders.rs`) are checked by naga and compiled the same way. There is no offline shader build step to port. Pipeline creation cost is the risk on mobile: 886 ms for the ten scene pipelines on DirectX 12 and 76 ms on Vulkan with the driver cache (measured on Paul's PC during M12, PR #182); the disk pipeline cache (PI-3) works on Vulkan, so Android benefits once its cache folder exists (section 3.2). Metal has no wgpu pipeline cache **[check]**.

### 4.5 The camera has no roll and a symmetric frustum

`render-types/src/camera.rs`: `Camera { position, look_at, fov_y_degrees }`. Every view is built in one function, `renderer/lighting.rs` `camera_matrices`: `look_at_mat4(position, look_at, Vec3::Y)` and a symmetric `perspective(fov_y, aspect, NEAR, FAR)`. A headset needs each eye's full orientation (a tilted head rolls the view) and an asymmetric frustum (OpenXR gives four angles per eye). Because there is one choke point, the change is small in code (a projection enum and an optional orientation) but touches a file the realism thread is editing (`renderer/lighting.rs`), so it needs a heads-up there. Screen-space and temporal effects keep one history per view; a second eye needs a second set (`FrameTargets`, `History`).

### 4.6 Scripting on each target

`mlua` 0.12 builds Luau from source (`luau0-src` `=0.22.0`) with the C++ compiler; codegen (`luau-jit`) supports x86-64 and AArch64 and only runs for `--!native` scripts (roadmap L3). Android allows JIT. **iOS forbids it**, so the `luau-jit` feature has to be off for `target_os = "ios"`. Cargo can't turn a workspace dependency's feature off per target, so the feature moves into a target-specific dependency table in `crates/script/Cargo.toml`. Scripts still run, interpreted; `--!native` simply does nothing there.

## 5. ARM64

- **macOS on Apple silicon already ships**: the release packages are universal, and Paul's MacBook Pro (arm64) passed `check-packages.py` (packaging thread, PR #81). So ARM64 code generation, Luau codegen on A64 and the Metal backend are exercised on the desktop today, though macOS is not verified on every change.
- **Linux ARM64** had never been built. For this assessment the test runner, the dedicated server and the bots were cross-built for `aarch64-unknown-linux-gnu` and run under user-mode emulation (section 12): game tests pass and S10k runs. That shows the simulation stack (physics, scripts, characters, navigation, animation) has no x86-only code. It says nothing about speed.
- **Windows on ARM** was not tried. The `static-dxc` prebuilt and `intel_tex_2`'s prebuilt kernels are named for x86-64 and arm64 on some OSes only **[check before offering it]**. Not needed for the AXP targets.
- Physics and the network wire don't depend on the architecture: cross-machine determinism is explicitly not required (development policy), and the wire is postcard (fixed little-endian varints) and JSON greetings.

## 6. Third-party dependencies, SDKs and licences

### 6.1 The player's dependency tree per target

`cargo tree -p axcenity-player -e normal --target <triple>` on this commit:

| Target | Crates | Only on this target |
|---|---|---|
| `x86_64-unknown-linux-gnu` | 406 | (baseline) |
| `aarch64-linux-android` | 363 | `android-activity`, `ndk`, `ndk-sys`, `ndk-context`, `jni`, `jni-sys`, `android-properties`, `android_system_properties`, `num_enum`, `simd_cesu8` and a few build helpers |
| `aarch64-apple-ios` | 360 | `objc2-ui-kit`, `objc2-metal`, `objc2-quartz-core`, `coreaudio-rs`, `objc2-audio-toolbox`, `objc2-avf-audio`, `block2`, `dispatch2`, `raw-window-metal` and other `objc2-*` |

Every key runtime dependency has Android and iOS code: winit 0.30.13 (`platform_impl` has `android` and `ios`), wgpu 30.0.1 (Vulkan, Metal; `wgpu-core-deps-windows-linux-android`), cpal 0.18.2 (`host/aaudio`, `host/coreaudio`), kira 0.12.6 over cpal, memory-stats 1.2 (Linux/Android and macOS/iOS branches), mlua/Luau, rapier 0.36.1 (vendored), renet 2, libloading 0.8. gilrs compiles to a do-nothing backend.

### 6.2 Licences

Licences of the Android tree, as `cargo tree -f "{l}"` reports them: 173 `MIT OR Apache-2.0`, 58 MIT, 40 Apache-2.0 and the rest permissive (BSD, ISC, Zlib, Unlicense, CC0, 0BSD) **except**:

- **MPL-2.0** (file-level copyleft): `symphonia` and its codecs, `triple_buffer`, `audio_thread_priority` (through kira/cpal). These are **already in every desktop build**; MPL-2.0 allows distribution in an Apache-2.0 product as long as changes to those files are published. Nothing new on mobile.
- `self_cell` is `Apache-2.0 OR GPL-2.0-only`: Apache-2.0 is chosen.
- The Android-only and iOS-only crates are all MIT, Apache-2.0 or both.

New SDKs and their terms, none redistributed in the repository:

| SDK or library | Needed for | Licence / terms | Notes |
|---|---|---|---|
| Android NDK (r27 or later) and SDK platform tools | Building and installing Android players | Android SDK licence (developer accepts); NDK's `libc++_shared.so` is Apache-2.0 with LLVM exception and ships inside the APK | Not reachable from the cloud container (`dl.google.com` is blocked by its network policy); builds happen on Paul's PC or in a release workflow |
| Xcode and an Apple Developer account | Any iOS build, simulator or device | Apple's terms; signing only on a Mac | Paul's MacBook Pro can build; device installs need a team ID |
| OpenXR loader | PC VR and Quest | Apache-2.0 (Khronos) | On Quest the Khronos loader for Android **[check Meta's current loader guidance]** |
| `openxr` crate 0.22 (crates.io, current) | XR bindings | MIT OR Apache-2.0 **[check]** | Its `static` feature builds the loader with CMake; `loaded` finds the runtime's loader at run time |
| APK packaging (for example `xbuild` or `cargo-apk`, or Android's own `aapt2`/`apksigner`) | AXP2 | MIT/Apache crates or the SDK's tools | Milestone 20's decision: creators need no Android tools; choose in AXP2 |
| Steamworks | Already optional, loaded at run time (ADR-0054) | Valve's | Desktop and PC VR only; no Steam on mobile or Quest |

Every new dependency still follows the workspace rule: pinned once in the root `Cargo.toml` with a licence note, then `cargo hakari generate`.

## 7. Build system and cross-compilation

- One Cargo workspace, Rust 1.97.0 pinned (`rust-toolchain.toml`), edition 2024. Native code built from source by `cc`: Luau (C++), zstd, meshoptimizer, ufbx (editor), SQLite (editor), ring. All of these cross-compile with a target C/C++ compiler; Android needs the NDK's clang, iOS Xcode's.
- **cargo-hakari** lists only the four desktop triples (`.config/hakari.toml` `platforms`). Mobile builds still work (the hack crate simply unifies less), but the target triples should be added so feature unification is the same on every target.
- **No CI per push** (development policy; `CI` runs by hand, `Release` on tags). Checks for new targets have to be local scripts like `scripts/check-platform.sh`, run by whoever changes shared code. A mobile build in `release.yml` costs Actions minutes (macOS runners for iOS cost the most): Paul's rule is to tell him before any workflow change that runs.
- `Build Game` (`crates/editor/src/build_game.rs`) knows `ExportTarget::{Windows, MacOS, Linux}` and copies a prebuilt player from the release package. It has no architecture axis and no notion of a signed package; mobile and VR are new export targets (AXP7).

## 8. Input, audio, files and lifecycle

| System | Today | Android / iOS | XR |
|---|---|---|---|
| Keyboard, mouse | winit → `InputEvent`s (`player/src/input.rs`), input map actions | Hardware keyboards work through winit | Not used in a headset |
| Touch | winit `WindowEvent::Touch` → `InputKind::Touch` → `UserInputType.Touch` for scripts (`player/src/window.rs:440`, `core/src/input.rs`, `script/src/input.rs`) | Exists at the event level. Missing: `TouchEnabled`, on-screen controls, gestures (Milestone 20 Phases 82–83) | — |
| Safe areas | `ScreenInsets = DeviceSafeInsets` honoured by UI layout (`ui/src/lib.rs` `gui_area`) | Exists; needs the real insets from the OS | — |
| Gamepads | gilrs | No backend (reports none) | Replaced by XR actions |
| Soft keyboard | — | New (JNI on Android, winit IME on iOS) | — |
| XR poses and actions | — | — | New: controller poses as `InputObject`s, input-map actions bound to OpenXR actions |
| Audio | kira over cpal | AAudio / CoreAudio through cpal **[check]**; audio session handling and pause on background are new | Spatial audio already 3D; HRTF later |
| Files | Runtime files through `assets` (`safe_path`), saves through `save` | Game bytes from the APK or bundle, folders from the OS (section 3.2) | As desktop |
| Lifecycle | Window created once, hidden window keeps stepping | Suspend/resume with surface rebuild, low-memory, pause | Session states (idle, ready, focused, stopping) |

## 9. Networking and the dedicated server

- `net` uses renet over std `UdpSocket`s, netcode's handshake, an optional TLS token port, a relay for NAT traversal (MP5), UPnP/PCP/NAT-PMP port mapping, LAN broadcast discovery and Steam Networking Sockets loaded at run time. All of it is portable Rust over std sockets; nothing is x86- or desktop-specific apart from the gateway lookup's fallback (section 3.2).
- **Cross-architecture play.** For this assessment an x86-64 `axcenity-bots` joined an ARM64 `axcenity-server` (section 12): the wire is architecture-neutral in practice, as its format says.
- **Mobile networks.** Phones are usually behind carrier-grade NAT, where hole punching fails and the relay (MP5a, `crates/relay`) is the path. Hosting from a phone is a poor default; joining a dedicated or desktop host is the expected case.
- **iOS** requires the `com.apple.developer.networking.multicast` entitlement (granted by Apple on request) for UDP broadcast, so LAN discovery is off by default there (Milestone 20 decision). Joining by address or code works.
- **The handshake has no device class.** `Message::Hello` carries protocol, game, version, name, password, user id, class-defaults hash and rejoin key (`net/src/handshake.rs`). A server can't tell a phone or headset player from a desktop one, which AXP8 needs for input-fair rules and UI. Adding an optional field to the JSON greeting keeps older engines readable but raises `PROTOCOL_VERSION` (now 17).
- **Steam** stays a desktop (and PC VR) layer. Quest and phones use the engine's own join links and relay.

## 10. Tests, benchmarks and baselines

### 10.1 What exists

- 6,258 `#[test]`s across the workspace and 94 ignored benchmarks (counted with `grep` on this commit), Luau game tests run by `axcenity-test`, and `scripts/check-platform.sh`/`.ps1` (build, "player has no editor code", clippy, every test, doc tests, a game test run, the server with no display).
- `--bench` on every host with shared step names (`core::bench`), Tracy spans, per-pass GPU timing, `AXCENITY_BENCH_TIMELINE` CSVs, stress scenes, and **`axcenity-bench-check`**, which runs the scenes in `benchmarks/baselines.json` and fails on a slowdown over 10% (frames) or 30% (startup) against the machine's recorded numbers ([docs/benchmarks.md](../../benchmarks.md), "Regression check").

### 10.2 Desktop baselines on record

| Machine (`baselines.json`) | Recorded at | Scenes | Examples (median ms) |
|---|---|---|---|
| `desktop-9950x3d`: Ryzen 9 9950X3D, RX 9070 XT, Windows 11, Vulkan, pinned to CPUs 0–15 | `15965da` (mid-November, before M12's switch to DirectX 12 and the perf initiative) | S10k on test runner, server, editor Play, player; Farmhouse, General Store, Wet and Dry Patch | S10k player 7.12, server 3.85; Dry Patch Ultra 1440p 11.04 (GPU 10.91) |
| `desktop-9950x3d-fedora`: same hardware, Fedora, Mesa radv, pinned to CPUs 0–7,16–23 | `a9370a3b` + the 2026-11-25 rendering audit | Desert Homestead tour and still, at the owner's four configurations | Ultra still 5.51, Ultra tour 6.90, RT-all tour 12.55 |
| Desert Homestead against Unity 6.6 and Unreal 5.9 | 2026-11-28 ([performance-initiative/baselines.md](../performance-initiative/baselines.md)) | Six views and a tour, 1080p and 1440p | Tour at 1080p: Axcenity 203.3 fps, Unity 219.6, Unreal 184.2 |
| Cloud container (lavapipe) | Various | S10k CPU steps | Noisy; only for back-to-back A/B |

**Gaps that AXP must close before changing core systems (AXP1-B0 in [phases.md](phases.md)):**

1. The Windows baseline predates DirectX 12 as the Windows default and most of the performance initiative, so it no longer describes `main`.
2. There is **no macOS record at all**, though the MacBook Pro (Apple silicon, Metal, a tile-based GPU) is the closest machine Paul has to an iPhone and to a standalone headset's ARM CPU.
3. No baseline is tied to a single commit across machines, so a cross-platform change can't be checked against one reference.

### 10.3 What a mobile or XR baseline needs

A reference device per target (decision D6) and a way to run `--bench` on it (adb for Android, Xcode for iOS, the headset's runtime for XR), with results recorded as a new machine in `baselines.json`. No device numbers exist today, and none are claimed here.

## 11. Blockers by target, with severity

Severity: **Critical** (the target can't run at all until fixed), **High** (runs but not shippable), **Medium** (quality or reach), **Low** (polish).

### Android

| # | Blocker | Severity | Where | Fix (phase) |
|---|---|---|---|---|
| A0 | The player doesn't compile for Android until winit's `android-native-activity` (or `android-game-activity`) feature is on | Critical | root `Cargo.toml` `winit` | Turn the feature on for Android in the compile gate (AXP1-A, after D3) |
| A1 | No `cdylib` entry point (`android_main`) | Critical | `crates/player` | Player as a library (AXP1-C), Android shell (AXP2) |
| A2 | Game file read from beside the executable with `std::fs`; temp folder not writable | Critical | `player/src/main.rs` | Host hands the game's bytes and folders to the library (AXP1-B/C); Android reads them through `AssetManager` (AXP2) |
| A3 | Surface destroyed on background; no `suspended`, no surface rebuild | Critical | `player/src/window.rs`, `render/src/renderer.rs` | Surface replace in `Renderer` (AXP1-D), pause/resume (AXP2) |
| A4 | No save, log or pipeline-cache folder (env vars unset) | High | `save/src/lib.rs`, `render/src/pipeline_cache.rs` | Platform folders (AXP1-B) |
| A5 | No APK build, signing or install path; NDK unavailable in the cloud | Critical (for deployment) | — | AXP2 (developer path), AXP7 (editor export) |
| A6 | BC textures decoded to RGBA8 on the CPU: 4× memory, slow first frames | High | `assets/src/cooked.rs` | ASTC cook target (AXP3) |
| A7 | No touch controls or `TouchEnabled` | High | `ui`, `script` | Milestone 20 Phases 82–83 (AXP2) |
| A8 | Scene shader at exactly 8 storage buffers per stage | Medium (Critical on a device below the limit) | `lighting.wgsl`, `shader.wgsl` | Measure on reference devices (AXP2); pack buffers only if needed (AXP3) |
| A9 | No soft keyboard | Medium | — | JNI (AXP2) |
| A10 | No thermal, frame-cap or low-memory handling | Medium | — | AXP3 |
| A11 | No gamepads (gilrs has no backend) | Low | — | Later; winit's Android key events may cover basic pads **[check]** |

### iOS and iPadOS

| # | Blocker | Severity | Where | Fix (phase) |
|---|---|---|---|---|
| I1 | No `staticlib` and Xcode project | Critical | `crates/player` | AXP1-C, AXP6 |
| I2 | Luau JIT built in; forbidden by App Store rules | Critical (store), High (sideload) | root `Cargo.toml` `mlua` features | Target-gated feature (AXP1-A) |
| I3 | Lifecycle, folders, game bytes | High | As A2–A4 | AXP1-B/C/D |
| I4 | Signing and builds need a Mac with Xcode | Critical (for deployment) | — | AXP6 on Paul's MacBook |
| I5 | LAN discovery needs the multicast entitlement | Medium | `net/src/discovery.rs` | Off by default (AXP6/AXP8) |
| I6 | Texture formats, touch, keyboard | High | As A6, A7, A9 | AXP2/AXP3 work reused |

### PC VR (OpenXR)

| # | Blocker | Severity | Where | Fix (phase) |
|---|---|---|---|---|
| V1 | No OpenXR session, swapchains or frame loop | Critical | new | AXP4 |
| V2 | wgpu device must be created with the instance/device extensions OpenXR asks for, and swapchain images wrapped as wgpu textures | Critical (main technical risk) | `render/src/adapters.rs`, `renderer.rs` | wgpu-hal 30 has the hooks: Vulkan `Instance::init_with_callback`, `Adapter::open_with_callback`, `Device::texture_from_raw`; DirectX 12 `raw_device`, `raw_queue`, `texture_from_raw`; wgpu `create_device_from_hal`, `create_texture_from_hal`. Needs `unsafe` in a new allowed place (decision at AXP4) |
| V3 | `Camera` has no roll and no asymmetric frustum; effects keep one history | Critical | `render-types/src/camera.rs`, `renderer/lighting.rs`, `renderer/temporal.rs` | Camera generalisation (AXP1-E), second view's history (AXP4) |
| V4 | Two eyes at 90 Hz | High | `render` | Two passes first; `Features::MULTIVIEW` exists in wgpu 30 on Vulkan, DirectX 12 (view instancing) and Metal, adopt if measured worth it (AXP4) |
| V5 | Windows renders on DirectX 12 by default, and wgpu 30's Vulkan was 25–75% slower on Paul's GPU (M12) | High | `render/src/adapters.rs` | Decision D5 |
| V6 | XR input and comfort (teleport, snap turn) | High | `player`, `gameplay` | AXP4 |

### Standalone VR (Quest class)

All Android blockers (A1–A10), all PC VR blockers (V1–V4, V6), plus: the Android OpenXR loader and manifest entries (Critical), a 72–90 Hz budget on a mobile GPU (High; mobile preset plus fixed foveation, which wgpu doesn't expose **[check]**), and Quest store packaging (Medium, AXP7).

## 12. Commands run for this assessment

All on the cloud container (4 vCPU, x86-64, Ubuntu), commit `e6460e1d`:

| What | Command | Result |
|---|---|---|
| ARM64 Linux cross-build | `cargo build --release --target aarch64-unknown-linux-gnu -p axcenity-testing -p axcenity-server` (linker `aarch64-linux-gnu-gcc`) | **Built**, no source change (9 min 52 s) |
| ARM64 game tests | `qemu-aarch64 axcenity-test crates/samples/projects/{character,abilities,caves,dialogue}` | **3, 4, 1 and 5 passed, 0 failed** |
| ARM64 S10k | `axcenity-test --make-s10k`, then `--bench 120` under qemu | **Ran to completion**. Times are emulated (≈213 ms a frame) and mean nothing about ARM hardware |
| Cross-architecture multiplayer | ARM64 `axcenity-server crates/samples/projects/character --port 47900` (qemu, secured mode: TLS token port, encrypted packets) with x86-64 `axcenity-bots … --count 4 --seconds 30` | **4 of 4 joined** (join p50 0.79 s), 0.0% loss, **0 corrections**, round trip p50 17 ms, each bot sending 13.5 KB/s and receiving 18.4 KB/s; all left cleanly |
| Android compile check | `cargo check --target aarch64-linux-android -p axcenity-player -p axcenity-server`, C/C++ compiled by the GNU AArch64 cross compiler as a stand-in (the NDK can't be downloaded here) | **Fails as the repository stands**: `android-activity` 0.6.1 stops with "Either `game-activity` or `native-activity` must be enabled" (winit 0.30 needs its `android-native-activity` or `android-game-activity` feature; decision D3). **With `android-native-activity` added to the workspace's `winit` entry (a local edit, not committed) every crate checks, with no warnings from engine crates** |
| iOS compile check | `cargo check --target aarch64-apple-ios -p axcenity-player`, the same stand-in compiler (ring's Mach-O assembly through clang for iOS with a stub `TargetConditionals.h`, a stub `xcrun`) | **Passes with no source change** (2 min 33 s), no warnings from engine crates. Luau's codegen was still built: the JIT gate (I2) is a policy fix, not a compile fix |
| Dependency trees and licences | `cargo tree -p axcenity-player -e normal --target <triple> -f "{p}\|{l}"` | Section 6 |

A compile check proves the Rust code type-checks for the target and every build script finishes; it does **not** prove the program links, starts, draws or sounds right on a device. Not run: anything on a phone, a headset, Xcode, the NDK, Windows on ARM, or a GPU benchmark (Paul's PC was busy with grass timing; AXP1-B0 schedules the desktop runs).
