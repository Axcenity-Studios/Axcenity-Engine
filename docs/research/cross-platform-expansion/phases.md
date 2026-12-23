# AXP phases: plan and acceptance criteria

The plan built on the [assessment](assessment.md). **AXP1 is proposed in detail for Paul's approval; AXP2 to AXP8 are outlines** whose criteria will be sharpened when each starts, after the phase before it has measured what it needs to. Decisions D1–D9 are in [README.md](README.md#decisions-for-paul).

Complexity: **S** about one PR of a few hundred lines, **M** two to four PRs, **L** five to ten PRs, **XL** more, or new hardware and toolchains. They are rough sizes, not calendar promises.

## Rules every phase follows

- **Desktop doesn't regress.** Every PR that touches `player`, `render`, `render-types`, `scene`, `sim`, `script`, `assets`, `save` or `net` runs `scripts/check-platform.sh` (Linux) and says what ran. One that could cost frame time runs `axcenity-bench-check` before and after on the same pinned machine, alternating builds (docs/benchmarks.md). A slowdown over **3% median frame, 5% 1% low or 5% memory** on any desktop scene is investigated before merge (the performance initiative's thresholds); bench-check's 10% gate is the hard stop.
- **Pictures don't change by accident.** Rendering refactors keep desktop output pixel for pixel (`every_example_renders` and the snapshot tests), or say why not.
- **One codebase.** Platform code goes behind the small platform module AXP1 adds, or in the platform's own shell crate. No forks of `render`, `sim` or `script`.
- **Nothing is claimed untested.** A phase's device criteria are ticked only from runs on that device, with the device named in the PR.
- **Paul's standing rules.** PRs open in the order they should merge and stay conflict-free with `main`; no new automatically triggered workflow; tell Paul before anything starts a release run; new dependencies pinned in the workspace with a licence note and `cargo hakari generate`; wiki pages updated in the same PR (`python scripts/check-wiki.py`).

## AXP1: cross-platform architecture and portability foundation (proposed)

**Goal.** Make the runtime ready to be hosted by something other than a desktop window, without changing desktop behaviour, so AXP2 (Android), AXP4 (PC VR) and AXP6 (iOS) each start by adding a shell, not by refactoring the engine. Everything in AXP1 is testable on the desktop and in the cloud; none of it needs a phone or a headset.

**Not in AXP1:** Android or iOS shells, packaging, ASTC, a Mobile preset, OpenXR, touch controls. Those are their phases' work.

**Policy fit.** Each item is a refactor or an extension point that adds no second code path to test on the desktop (development policy rule 4), so AXP1 can start before the Platforms section of the policy changes (decision D1).

### Work items, in merge order

| ID | Item | What changes | Complexity |
|---|---|---|---|
| **B0** | **Desktop baselines at one commit** | Run `axcenity-bench-check` at the AXP1 start commit on the 9950X3D under Windows (DirectX 12, `--machine desktop-9950x3d`, refreshing the mid-November record) and under Fedora (all scenes, not only Homestead), and record a **new machine** for the MacBook Pro (`laptop-mbp-arm64`: S10k on every host, `part`, `character`, Farmhouse). Also save each machine's `check-platform` summary. Commit the numbers in one PR. Needs Paul's PC in a quiet window (after the grass thread's timing) and the Mac | S (PC/Mac time) |
| **A** | **Target compile gate** | `scripts/check-targets.sh` (and a `.ps1`): `cargo check` of `axcenity-player` and `axcenity-server` for `aarch64-linux-android`, `x86_64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `aarch64-unknown-linux-gnu`, with the real NDK or Xcode when present and a clear "skipped" otherwise. winit's `android-native-activity` feature is turned on (D3; it only affects Android builds, and without it the player doesn't compile there). `luau-jit` moves to a target table in `crates/script/Cargo.toml` so iOS builds Luau without codegen (desktop and Android unchanged). Add the mobile triples to `.config/hakari.toml` `platforms` and regenerate. Docs: `docs/architecture/portability.md`, wiki Platform-Support and Build-and-Run | S |
| **B** | **Platform folders** | One module (proposed `core::platform`, no new crate) answering *where* for data, saves, cache, logs and temp. Desktop answers are exactly today's (`%APPDATA%`, `~/Library/Application Support`, XDG); a host can set them before anything asks (Android will pass the activity's internal and cache paths; iOS its container's `Library` and `tmp`). `save::saves_folder`, `render::pipeline_cache::folder`, the player's logs and its unpack folder read from it | S–M |
| **C** | **Player as a library** | `crates/player` gets a `lib.rs` with `run(Launch) -> Result<()>`, where `Launch` holds the arguments, where the game comes from (a folder, a `.axgame` path, **or the game's bytes**), and the event loop to run on. `main.rs` becomes a few lines that parse arguments and call it. Behaviour, flags, logs and exit codes don't change. This is Milestone 20 Phase 84's first bullet, brought forward | M |
| **D** | **Surface replace and suspend/resume** | `Renderer` can drop its surface and take a new one for a new window while keeping the device, pipelines and uploads (`Renderer::release_surface`, `Renderer::attach_surface`). The player implements `ApplicationHandler::suspended` (release the surface, stop drawing) and lets `resumed` re-attach when a window already existed. On desktop `suspended` never comes from winit, so this path is exercised by tests that release and re-attach around frames, and by a debug switch (`AXCENITY_TEST_SUSPEND_EVERY=<frames>`) for a manual soak on each desktop OS | M |
| **E** | **Camera orientation and off-axis projection** | `render_types::Camera` keeps `position`, `look_at`, `fov_y_degrees` and gains an optional `up` (roll) and a `Projection` (`Symmetric` as today, or `Angles { left, right, up, down }` as OpenXR reports per eye). `renderer/lighting.rs` `camera_matrices` is the only place that builds the matrices; culling and every pass already read them from there. Desktop pictures stay pixel-identical. The realism thread edits `renderer/lighting.rs`: message it before opening the PR | S |
| **F** | **Limits check for smaller GPUs** | A test-only way to open a device with a given `wgpu::Limits` and feature set (the `TextureRenderer::limit_capabilities` pattern), and a test that draws the sample projects with a "no BC, no timestamps, compute on, WebGPU-default limits" profile and checks for no validation errors and a non-black frame. It reports the shaders' storage-buffer, sampled-texture and vertex-attribute counts per pipeline, so AXP2 compares them against the reference devices' real limits on day one | S–M |
| **G** | **Record the decisions** | An ADR, "The player is a library hosted per platform", and updates to the development policy's Platforms section as Paul decides (D1), `docs/plans/axcenity-engine-unified.md` Milestone 20's header (superseded by AXP, D9), wiki Platform-Support, System-Dependencies and Execution-Lifecycle | S |

Total: **M–L** (about seven PRs, two of them small).

### AXP1 acceptance criteria

- [ ] B0: `benchmarks/baselines.json` has records for Windows (DirectX 12), Fedora and the MacBook Pro, all at the same commit, each recorded twice with every frame measure within 5% between the two runs.
- [x] A: `scripts/check-targets.sh` passes `cargo check` for all five triples on Linux (cloud: with the stand-in C compiler; Paul's PC: with the NDK if installed), and `cargo tree -p axcenity-script --target aarch64-apple-ios -e features` shows no `luau-codegen`, while the desktop and Android trees still have it.
- [ ] A: `cargo hakari verify` reports no new drift from the platform change (it already fails on `main`; the PR shows before and after).
- [x] B: unit tests show every desktop folder unchanged (same paths for the same environment as before), and that a host-set folder wins for saves, cache, logs and the unpack folder.
- [ ] C: `axcenity-player` with each of its documented flag combinations behaves as before: the player tests, `check-packages.py` Build Game runs on Linux, and a Windows and Mac start of a built game (PC/Mac hand checks). Windows done 2026-12-02 (16 launch options and a built game, [windows-checks.md](windows-checks.md)); the Mac still to do.
- [x] C: a test runs a game from bytes in memory (no file on disk), the path Android and iOS will use.
- [x] D: a test releases and re-attaches the surface 100 times around drawn frames on lavapipe with no validation error, no growth in `RenderStats` resource counts, and the same frame before and after.
- [ ] D: a 10-minute desktop soak with `AXCENITY_TEST_SUSPEND_EVERY=300` on Linux and Windows keeps playing, sound and picture intact (hand check). Linux passed 2026-12-01; Windows (virtual machine, Radeon 610M) passed for picture and log 2026-12-02; the sound by ear is still open ([windows-checks.md](windows-checks.md)).
- [x] E: every existing snapshot and render test is unchanged; new tests show an `Angles` projection with equal angles matches `Symmetric`, and a rolled `up` turns the picture.
- [x] F: the limits test passes for every sample project at the stated profile, and its report lists each pipeline's resource counts.
- [ ] Performance: S10k (test runner, server, player) and the owner's projects in bench-check show no slowdown over 3% median against B0 after C, D and E, on Windows and Fedora.
- [ ] `scripts/check-platform.sh` passes on Linux after each PR, and `check-platform.ps1` on Windows once after D.

### AXP1 testing

| Kind | Where | What |
|---|---|---|
| Automated, every PR | Cloud container | `cargo test` of the touched crates, clippy, `check-targets.sh`, `check-wiki.py` |
| Automated, before merge of C, D, E | Cloud container | `scripts/check-platform.sh` (the full suite; disk-heavy, see project notes) |
| Benchmark | Paul's PC (Windows and Fedora), pinned | bench-check before and after C+D+E, against B0 |
| Hand check | Windows PC, MacBook | Built game starts; suspend soak; window minimise and restore |

### AXP1 risks

- **The player is 26,000 lines with tests that build `App` directly** (`player/src/input_tests.rs` and others). Moving the loop into a library touches many files. Mitigation: C is a move, not a rewrite: same modules, `main.rs` shrinks, tests keep their paths.
- **Surface replace touches the frame overlap logic** (ADR-0052, one frame ahead). Mitigation: release waits for the GPU (`wait_for_frame_before`) first; tests cover it.
- **Shared files with other threads**: `renderer/lighting.rs` (realism thread), `crates/player` (game menu and Steam threads). Mitigation: message the owner before each PR, fetch `main` before pushing, keep PRs small.

## AXP2: native Android runtime and deployment (outline)

**Scope.** `crates/player-mobile` (built as a `cdylib` with `android_main` for Android, NativeActivity per Milestone 20, D3; the same crate hosts iOS in AXP6; first called `player-android`), reading `game.axgame` from the APK's assets through `AssetManager` into AXP1's bytes path; folders from the activity; suspend/resume (pause scripts, physics and audio, autosave); touch controls and `TouchEnabled` (Milestone 20 Phases 82–83); soft keyboard through JNI; a developer script that builds, packs, installs and runs a game over adb and streams its log; arm64 devices plus the x86_64 emulator. Vulkan 1.1 only (D4).

**Acceptance criteria.**
- `part`, `character` and the Third Person template start on the reference Android phone and on the emulator, and every sample with game tests passes its tests on the phone (`axcenity-test` built for Android, run over adb).
- 50 background/foreground cycles: no crash, the same world state, sound and picture back within 1 s, and no growth over 5% in resident memory.
- A save slot survives closing and reopening the app and reinstalling a newer build.
- A TextBox opens the soft keyboard and the typed text reaches Lua.
- Cold start to first frame and frame time of `part`, `character` and S10k recorded on the reference phone in `baselines.json` (first Android machine record). Thermal behaviour over 10 minutes recorded (frame time at minute 1 and 10).
- Desktop: AXP1's performance criterion still holds.

**Testing.** Emulator runs in the cloud are not possible (no NDK, no KVM); runs are on Paul's PC with the NDK and the phone over USB. **Complexity: L.** Hardware: the Google Pixel 10 Pro XL (owned), and the Samsung Galaxy A52s 5G as the reference phone (D6).

## AXP3: mobile rendering and performance (outline)

**Scope.** Milestone 20 Phase 85: a **Mobile** preset chosen by default on phones, ASTC 4×4/6×6 cooking (ETC2 only if a reference device lacks ASTC) as a build-target field using the existing `intel_tex_2`, frame-rate cap 30/60, thermal steps on render scale, a low-memory response (release undrawn meshes and textures, ADR-0051's budgets lowered), thread-pool caps for mixed big/little cores, and any shader packing the reference devices' limits require (A8). Every decision about which pass to drop comes from a per-pass GPU timing on the device (`AXCENITY_BENCH_TIMELINE` `.gpu.csv` already exists).

**Acceptance criteria** (Milestone 20's, with numbers to confirm when AXP2 has measured the devices):
- The graphics reference scene holds 30 FPS and the Third Person template 60 FPS at the Mobile preset on the reference Android phone, for 10 minutes, with 1% lows recorded.
- An ASTC build of the reference scene uses at most a third of the texture memory of the RGBA8-decoded build (measured, not computed).
- A forced thermal warning lowers the render scale and the game keeps running.
- Every graphics feature runs or falls back with a note on the reference devices: no crash, no blank screen.
- Desktop presets and pictures unchanged; desktop bench-check within 3%.

**Complexity: L.**

## AXP4: OpenXR PC virtual reality (outline)

**Built on Axcenity XR** ([xr/README.md](../xr/README.md), decision XD5 of 2026-12-07): this phase is XR5. The OpenXR session, tracked frames and headset info come from the `xr` crate (XR1, XR2); AXP4 adds rendering into the headset and play. Paul approved its plan on 2026-12-08: [VR play](../vr-play/README.md), phases VR1–VR9, which is where its progress is kept (VR1, the spike's scene in the headset from `axcenity-player --vr`, is built; Vulkan through OpenXR on Windows too for now, D5).

**Scope.** A spike first (one PR with measurements): the player renders `part` into an OpenXR swapchain on PC VR at the headset's rate, through wgpu-hal interop (assessment V2). Then: per-eye cameras from AXP1-E, a second history for temporal effects, a **VR preset** (no motion blur, no depth of field, TAA history per eye, render scale from the runtime's recommended size), XR actions bound to the input map, controller poses as `InputObject`s, comfort tools (teleport, snap turn, vignette) as `gameplay` systems, `UserInputService.VREnabled`. Multiview (`Features::MULTIVIEW`) only if two passes measure too slow. Backend per D5.

**Acceptance criteria.**
- `part` and the Third Person template run in a PC VR headset at its native rate with fewer than 1% of frames missed over 5 minutes, as the OpenXR runtime's own timing reports (SteamVR or the Meta runtime frame timing).
- Both eyes match: a test renders a stereo pair on lavapipe and checks the eye offset and that each eye equals a mono render from that eye's camera.
- Controllers move tools and characters through input-map actions with no script changes; teleport and snap turn work in the template.
- Desktop (flat) play is unchanged and within 3% in bench-check.

**Complexity: L.** Hardware: the Meta Quest 3 over Link (owned), and the Valve Index for SteamVR's runtime (D6).

## AXP5: standalone virtual reality (outline)

**Built on Axcenity XR:** this phase is XR6, on the `xr` crate.

**Scope.** AXP2's Android shell plus AXP4's XR loop on a Quest-class headset: the Android OpenXR loader and manifest, the Mobile preset tuned for 72–90 Hz, fixed foveation if wgpu exposes it (else a measured lower eye resolution), and Quest packaging.

**Acceptance criteria.** The Third Person template at 72 Hz with under 1% missed frames over 10 minutes on the reference headset; suspend/resume through the headset's menu keeps state; desktop and Android unchanged. **Complexity: L.** Hardware: the Meta Quest 3 (owned), and the Meta Quest 2 as the reference headset (D6).

## AXP6: iOS and iPadOS (outline)

**Scope.** Milestone 20 Phase 87: a `staticlib` of the player library, a generated Xcode project (name, icon, launch screen, orientation, capabilities kept across re-exports), Metal, no JIT (AXP1-A), the AXP2 touch and keyboard work through winit's IME, audio session handling, iPad window sizes and pointer support, simulator and device runs from Paul's MacBook.

**Acceptance criteria.** `part`, `character` and the Third Person template run in the iOS simulator and on the reference iPhone; background/foreground and saves as AXP2's criteria; the iPad build respects split view sizes and safe areas; frame time recorded on the device. **Complexity: L.** Hardware: the Apple iPhone 15 Pro Max (owned), the iPhone 13 as the reference iPhone and the iPad 10th generation (2022) (D6), and an Apple Developer team ID.

## AXP7: unified editor build and export (outline)

**Scope.** Milestone 20 Phases 82 (device preview in editor Play), 86 (Build Game > Android, no Android tools needed by the creator), 87's export half (Build Game > iOS writes an Xcode project), 88 (store-ready builds: AAB, TestFlight archive, the store check), and VR targets (a PC VR flag on desktop builds, Quest builds). `ExportTarget` gains an architecture and a kind (desktop, mobile, headset); prebuilt players for each target in the release packages (a `release.yml` change: tell Paul first, D7).

**Acceptance criteria.** From a computer with no Android tools, Build Game > Android makes an APK that installs and runs the Third Person template on the reference phone; Build Game > iOS on a Mac with Xcode runs it in the simulator and on the device; Build Game > Quest installs on the headset; re-exporting keeps save slots; the device preview shows the phone's safe areas and `TouchEnabled`. **Complexity: XL.**

## AXP8: cross-platform multiplayer (outline)

**Scope.** Desktop, Android, iOS and VR players in one session on a dedicated server, a desktop host, or the relay: an optional device class in the handshake (`PROTOCOL_VERSION` raised), per-device input fairness rules (`Players.CharacterAuthority` already supports server authority), bandwidth and update rates suited to mobile networks, reconnect after a phone backgrounds the app (MP2's 60 s rejoin), iOS without LAN discovery unless entitled.

**Acceptance criteria.** A 30-minute session on `axcenity-server` with at least two desktop, one Android, one iOS and one VR player: no disconnects, no correction storms (MP6a's correction counts within the desktop-only baseline), round trip and bandwidth per player recorded; a phone backgrounded for 30 s rejoins its character; desktop server bench-check unchanged. **Complexity: M** (most of the transport already exists).

## How AXP maps onto Milestone 20

| Milestone 20 phase | Goes into |
|---|---|
| 82 Mobile preview in the editor | AXP7 (and touch flags in AXP2) |
| 83 On-screen touch controls | AXP2 |
| 84 The mobile player | AXP1-C/D (library, lifecycle) and AXP2/AXP6 (shells) |
| 85 Mobile graphics and performance | AXP3 |
| 86 Android export | AXP7 |
| 87 iOS export | AXP6 (player) and AXP7 (export) |
| 88 Store-ready builds | AXP7 |

Milestone 20's acceptance criteria are kept as written inside these phases unless a measurement shows one is wrong, in which case the change is noted in the phase's PR.
