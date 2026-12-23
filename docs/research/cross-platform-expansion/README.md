# Cross-platform expansion (AXP)

Paul's initiative of 2026-11-30, "Axcenity Engine — Cross-Platform Expansion Initiative": take the engine to **Android, iOS and iPadOS, PC virtual reality and standalone virtual reality** with one codebase, games made in the existing desktop editor and exported, desktop capability and performance kept, and compatibility with Axcenity's dedicated servers kept.

This folder is the initiative's record. A later session continues from **Progress** without repeating the assessment.

| File | What it holds |
|---|---|
| [assessment.md](assessment.md) | AXP0: readiness per target, the subsystems (architecture, OS-specific code, rendering, ARM64, dependencies and licences, build, input, audio, files, lifecycle, networking, tests and baselines), blockers with severity, and the commands that were run |
| [phases.md](phases.md) | AXP1 in detail (work items in merge order, acceptance criteria, testing, risks) and AXP2–AXP8 as outlines with criteria; how Milestone 20 folds in |
| This file | Summary, decisions for Paul, progress |

Earlier records this builds on: [research/platform-expansion.md](../platform-expansion.md) (R20) and Milestone 20 in `docs/plans/axcenity-engine-unified.md`.

## Summary

- **The runtime is already portable.** Only the player ships; it never links the editor. Runtime crates hold OS-specific code in seven small places (folders, the game file's location, video memory, the gateway lookup). Every runtime dependency (winit, wgpu, cpal/kira, mlua/Luau, rapier, renet) has Android and iOS code paths. On this commit the player **type-checks for iOS** with no change, and the player and server **for Android** once winit's Android activity feature is turned on (one line in `Cargo.toml`; it fails without it). The test runner, server and bots **build and run on ARM64 Linux** with no change: game tests pass, S10k runs, and x86-64 bots play on an ARM64 server with no losses or corrections. None of this has run on a phone or headset yet.
- **What's missing is the shell and the content path, not the engine.** Per OS: an entry point (`cdylib`/`staticlib`), suspend/resume with a rebuilt GPU surface, app folders, reading the game from the package, packaging and signing. For mobile GPUs: ASTC textures (BC7 is decoded to RGBA8 today, 4× the memory) and a Mobile preset. For headsets: OpenXR swapchain interop (wgpu 30 has the hooks), and a camera with roll and per-eye asymmetric frustums (today's `Camera` has neither).
- **No rewrite is needed.** The largest refactor is turning the player binary into a library, which Milestone 20 already decided.
- **Two corrections to Milestone 20**: the workspace now builds Luau's JIT (L3), so iOS needs it gated per target; gilrs compiles on mobile with a do-nothing backend, so it needn't be excluded.
- **Desktop baselines are partly stale**: Windows is from mid-November (before DirectX 12 became the default), and there is no macOS record. AXP1 starts by recording all three desktop machines at one commit.

## AXP1 (approved 2026-11-30)

Seven PRs, in merge order, all testable on the desktop and in the cloud: **B0** desktop baselines at one commit (Windows, Fedora, MacBook), **A** a target compile gate script plus Luau JIT gated off for iOS, **B** platform folders, **C** the player as a library (game from a folder, a file or bytes), **D** surface release/re-attach and suspend/resume, **E** camera roll and off-axis projection, **F** a smaller-GPU limits test, **G** the ADR and doc updates. Complexity **M–L**. Criteria and tests: [phases.md](phases.md#axp1-cross-platform-architecture-and-portability-foundation-proposed).

## Decisions for Paul

Paul approved AXP1 as proposed on 2026-11-30, with the recommended options for D1 (a), D3 (a), D4 (a), D7 (a) and D9 (a); [ADR-0056](../../../wiki/Architecture/Architecture-Decisions/ADR-0056-The-Player-Is-A-Library-Each-Platform-Hosts.md) records them. Paul named the reference hardware and his owned test devices (D6) on 2026-12-01; see [Reference hardware](#reference-hardware).

| # | Decision | Options | Recommendation |
|---|---|---|---|
| D1 | The development policy defers mobile and web | (a) keep the deferral through AXP1, lift it for each target as its phase starts; (b) lift it now for all AXP targets | **(a)**: AXP1 is policy-compatible (rule 4); change the Platforms section when AXP2 starts |
| D2 | Phase order | (a) as briefed: Android, mobile perf, PC VR, standalone VR, iOS; (b) allow the AXP4 PC VR spike in parallel after AXP1, since it needs only the desktop and a headset | **(a)**, with (b) only if a headset is at hand before an Android phone |
| D3 | Android activity type | (a) NativeActivity: no Java, no Gradle (Milestone 20's choice); (b) GameActivity: better soft keyboard and input, but needs Gradle and Java | **(a)**; revisit if the JNI keyboard proves poor in AXP2 |
| D4 | Graphics floor | (a) Vulkan 1.1 on Android (API 29+), Metal on iOS, no GLES; (b) also GLES 3 | **(a)**: skinning, grass and particles need compute and vertex-stage storage buffers; GLES would need a second renderer path |
| D5 | PC VR graphics API on Windows | (a) Vulkan through OpenXR (one interop path, shared with Quest; but wgpu 30's Vulkan measured 25–75% slower than DirectX 12 on the RX 9070 XT in M12); (b) DirectX 12 interop (keeps the faster backend; a second interop path) | Spike on **(a)**, measure both in AXP4, decide with numbers |
| D6 | Reference hardware | Which Android phone, iPhone/iPad, PC VR headset and standalone headset to measure on | **Decided 2026-12-01**: the matrix in [Reference hardware](#reference-hardware) |
| D7 | Building mobile players | (a) local scripts on Paul's PC/Mac only (policy); (b) also `release.yml` jobs (Actions minutes, macOS runners cost most) | **(a)** until AXP7; then a release-only job, told to Paul first |
| D8 | Luau speed on iOS | Interpreter only (forced by App Store rules) | Accept; `--!native` scripts run interpreted there |
| D9 | Milestone 20 | (a) AXP supersedes it, its criteria folded into AXP phases; (b) keep both | **(a)**, marked in the plan by AXP1-G |

## Reference hardware

Paul's matrix (D6, 2026-12-01). Benchmarks and acceptance criteria use exactly these devices. The devices Paul owns are where each phase is built and tested from its start. The proposed devices are older, slower ones chosen as the floor: a performance criterion that names the reference device passes only on that device, once it is at hand. No phase claims a result on a device that isn't at hand.

| Platform | Device | Status | Used by |
|---|---|---|---|
| Desktop PC | Ryzen 9 9950X3D, RX 9070 XT, 64 GB RAM | Owned | B0 and every desktop check |
| Android | Google Pixel 10 Pro XL | Owned | AXP2, AXP3: development and first device runs |
| Android | Samsung Galaxy A52s 5G | Proposed | AXP2, AXP3: the reference phone (performance floor) |
| iPhone | Apple iPhone 15 Pro Max | Owned | AXP6: development and first device runs |
| iPhone | Apple iPhone 13 | Proposed | AXP6: the reference iPhone (performance floor) |
| iPad | Apple iPad 10th generation (2022) | Proposed | AXP6: iPad sizes, safe areas and the iPad floor |
| PC VR | Meta Quest 3 over Link | Owned | AXP4: development and first headset runs |
| PC VR | Valve Index | Proposed | AXP4: a second runtime (SteamVR's OpenXR) |
| Standalone VR | Meta Quest 3 | Owned | AXP5: development and first headset runs |
| Standalone VR | Meta Quest 2 | Proposed | AXP5: the reference headset (performance floor) |

The MacBook (laptop-mbp-arm64) stays the machine that builds and runs the iOS simulator in AXP6 and gives B0's Mac record.

## Progress

| Phase | Status | PRs |
|---|---|---|
| AXP0 assessment and AXP1 plan | Done 2026-11-30 | #558 |
| AXP1-A target compile gate, NativeActivity, no Luau code generator on iOS | Merged 2026-12-01 | #560 |
| AXP1-B platform folders (`platform` crate) | Merged 2026-12-01 | #561 |
| AXP1-C the player as a library, game from bytes | Merged 2026-12-01 | #562 |
| AXP1-D surface release and re-attach, suspend and resume | Merged 2026-12-01 | #563 |
| AXP1-E camera roll and off-axis projection | Merged 2026-12-01 | #578 |
| AXP1-F small-GPU profile and shader resource table ([gpu-resources.md](gpu-resources.md)) | Merged 2026-12-01 | #580 |
| AXP1-G ADR-0056 and every AXP1 doc | Merged 2026-12-01 | #582, #665 |
| AXP1-B0 desktop baselines | Fedora recorded 2026-12-01 by the benchmark thread (branch `claude/project-thread-gco0ax`, not yet merged); Windows (DirectX 12) and the MacBook still to record | — |
| AXP1 GPU checks on the Fedora PC (RX 9070 XT), 2026-12-01 | On `main` 8cbd88b3, with E and F: `every_example_renders` on the small-GPU profile passed (37 s), and of the whole `axcenity-render` test suite 632 passed and 10 failed, all with a wgpu panic in the pipeline cache (`Cannot get non-existent resource PipelineCacheId`) that `main` had before AXP1 too (a cache handed to another instance's device; fixed by #664, after which two full runs passed). On each PR's own head, F's `gpu_limits` passed and E's failing tests passed run alone. In the cloud, 107 of the 122 tests E could affect passed one at a time, none failed | — |
| AXP1 hand checks | Fedora suspend soak passed 2026-12-01 (123 cycles in 10 min, `main` 9caf706c). Windows, 2026-12-02, in a Windows 11 virtual machine on the Radeon 610M ([windows-checks.md](windows-checks.md)): suspend soak passed (11 cycles), sound soak's log clean (Paul's ear check open), built game starts and draws, all 16 launch options pass. Not done: the same on the MacBook | — |
| Windows start on a small GPU | Found in the Windows checks: 13 s at every DirectX 12 start, 48 s at the first, window not responding; automatic quality 6 fps. Fixes: #703 (Low on small built-in cards), #706 (renderer made on its own thread, pipelines made once). DXC disk cache proposed ([windows-checks.md](windows-checks.md#options)) | #703, #706 |
| AXP2 stage 1: Android host (`crates/player-mobile`), game from the APK, app folders, log to logcat, `scripts/android/build-apk.sh` (build, install, run) | Started 2026-12-22 (Paul: start mobile). APK built in the cloud with NDK r29; first phone run on the Pixel 10 Pro XL to do | (this PR) |
| AXP2 stage 2: background and foreground (game stands still and silent, players' data written, fingers and keys let go), safe area from Android's window insets, Back as Escape, on-screen keyboard for TextBoxes | Built 2026-12-22, tested on the desktop; phone run to do | (stage 2 PR) |
| AXP6 stage 3: iOS host (`axcenity-ios` program, bundle folders, safe area from winit), `scripts/ios/build-app.sh` (Simulator and phone builds, signing, install, run) | Built 2026-12-22; type-checked and linted for iPhone and the Simulator in the cloud; first Mac build, Simulator and iPhone 15 Pro Max runs to do. The Xcode project moves to Build Game > iOS (AXP7) | (stage 3 PR) |
| AXP3–AXP5, AXP7, AXP8 | Outlined | — |
