---
title: "ADR-0056: The player is a library each platform hosts"
type: adr
adr: 56
adr_status: Accepted
date: 2026-12-01
supersedes: "docs/plans/axcenity-engine-unified.md Milestone 20's plan for mobile (deferred), folded into the cross-platform expansion"
superseded_by:
affects: [player, render, render-types, platform, script, scene]
source: [crates/player/src/lib.rs, crates/player/src/main.rs, crates/platform/src/lib.rs, crates/render/src/renderer.rs, crates/render-types/src/camera.rs, crates/render/src/adapters.rs, scripts/check-targets.sh]
docs: [docs/research/cross-platform-expansion/README.md, docs/research/cross-platform-expansion/phases.md, docs/architecture/portability.md, docs/development-policy.md]
tags: [adr, platforms, player]
---

# ADR-0056: The player is a library each platform hosts

- **Status:** Accepted (Paul approved the cross-platform expansion's AXP1 as proposed on 2026-11-30, with decisions D1a, D3, D4, D7 and D9 of `docs/research/cross-platform-expansion/README.md`)
- **Date:** 2026-12-01
- **Affected systems:** the player, the renderer's surface and camera, the app folders, Luau's code generator, the target checks

## Context and problem

Paul's cross-platform expansion (2026-11-30) takes games to Android, iOS and iPadOS, PC VR and standalone VR from one codebase, keeping the desktop's features and speed. The player was a desktop program: `main` read the command line, and the OS's environment said where saves and caches go. Android starts an app as a library inside an activity, iOS links it into an Xcode app, and a VR runtime hands over its own swapchain and per-eye views. Phones and tablets also take the window's surface away in the background, have no `HOME`, `APPDATA` or `XDG_*`, smaller GPUs, and on iOS forbid generating machine code at run time. Milestone 20 (deferred) already chose "one player, three shapes" for mobile.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| One player library with one entry point (`run(Launch)`); each platform's host is a thin shell that gives it the game, the folders and the event loop | One runtime for every platform; desktop flags, logs and exit codes unchanged; each piece testable on the desktop | The library's entry and the hosts must stay small and in step |
| A separate player per platform | Each free to differ | Features and fixes made several times; the desktop player stops being the reference |
| An engine-wide platform abstraction layer (window, files, GPU behind traits) | One seam for every OS difference | winit, wgpu, cpal and the standard library already are that layer; a second one is infrastructure before it's needed (development policy) |

## Decision

`axcenity-player` is a library, `axcenity_player::run(Launch)`, and the desktop program is a thin wrapper. A host passes the game (a folder, a file or a packed game's bytes), its event loop, and, where the OS has no environment to ask, the app's folders (`axcenity_platform::set_host_folders`). What differs per platform stays in the library it belongs to:

- winit runs Android through **NativeActivity** (no Java, no Gradle; D3);
- `script` builds Luau's code generator for every target **but iOS**, where scripts are interpreted;
- the renderer can **let go of its surface and take a new one** (`release_surface`, `attach_surface`) on the same GPU, for `suspended` and `resumed`;
- a frame can be **seen from a headset eye** (`DrawList::view`: roll and off-centre angles as OpenXR gives them);
- the GPU floor is **Vulkan 1.1 on Android and Metal on iOS, no GLES** (D4), checked as WebGPU's default limits (`adapters::small_gpu`).

Each of these defaults to what the desktop always did. Until a target's own phase starts it is a compile gate (`scripts/check-targets.sh`), not a supported platform; the development policy's Platforms section changes when AXP2 starts (D1a). Mobile players are built by local scripts, not GitHub Actions (D7).

## Reasons

- The desktop player stays the one reference: every change to the runtime is tested where the engine is developed, and nothing about a desktop frame changes.
- Each platform difference is a small, named seam with a desktop default and a test, rather than a layer over libraries that already handle the OS.
- Milestone 20's choices (NativeActivity, a `cdylib` for Android, a `staticlib` for iOS) carry over unchanged, so that plan's work isn't lost (D9).

## Consequences

- Hosts call `set_host_folders` before anything asks for a folder, and give the game as bytes from the app's package; the player unpacks it to the temp folder.
- A test cannot prove a target runs: `check-targets` proves it compiles. A platform is called supported only after its phase's device checks (the initiative's rule: no untested platform claims).
- Shaders must fit WebGPU's default limits (`renderer/tests/gpu_limits.rs`); the lit passes read 6 to 8 storage buffers a stage, over wgpu's downlevel 4, which AXP2 checks against the reference phone, the Samsung Galaxy A52s 5G (D6).
- `--!native` scripts are interpreted on iOS (D8): same results, slower.
- Revisit if a platform's host needs to own the frame loop (a VR runtime that must drive frames itself), or if wgpu gains a portable way to share a device between hosts.

## Implementation references

- Plan: `docs/research/cross-platform-expansion/phases.md`, AXP1 items A (#560), B (#561), C (#562), D (#563), E (#578), F (#580) and G (this record).
- Behavior: `docs/architecture/portability.md` ("Other targets", "Folders", "The player as a library", "Suspend and resume", "Headset views", "Smaller GPUs").
