---
title: "ADR-0068: The web player is wasm32-unknown-unknown on WebGPU, with a platform file layer"
type: adr
adr: 68
adr_status: Accepted
date: 2026-12-23
supersedes:
superseded_by:
affects: [platform, player, render, script, project, assets]
source: [crates/platform/src/fs.rs, crates/platform/src/lib.rs, crates/player-web/src/lib.rs, crates/player-web/web/index.html, crates/player-web/web/wasi.js, scripts/web/toolchain.sh, scripts/web/build.sh, scripts/check-targets.sh, clippy.toml]
docs: [docs/architecture/portability.md]
tags: [adr, platform, web]
---

# ADR-0068: The web player is wasm32-unknown-unknown on WebGPU, with a platform file layer

- **Status:** Accepted (Paul approved the browser plan, stages W1 to W6, 2026-12-23)
- **Date:** 2026-12-23
- **Affected systems:** `platform` (files, clocks), every crate the player links (their file and clock calls), `render` (one thread, sRGB views), `script` (no Luau code generator), the new `player-web` host

## Context and problem

Games should run in a browser so people can share and play them by link. The player is Rust on wgpu, winit and Luau (C++). In a web page `std::fs` has no files (every call fails, `Path::exists` is false), `std::time::Instant::now`, `SystemTime::now` and `std::process::id` panic, and there are no threads. The player's crates called those directly in about 300 places.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| `wasm32-unknown-unknown` + wgpu's WebGPU backend + winit's web backend | wgpu and winit support it; wasm-bindgen is the standard toolchain | Luau's C++ needs a C++ compiler and library for the target; no std files or clocks |
| Emscripten (`wasm32-unknown-emscripten`) | A C library, files and threads emulated | wgpu draws only through WebGL there; winit has no Emscripten backend |
| `wasm32-wasip1` / `wasip2` | std files through WASI | No browser APIs (no winit, no web-sys); a browser has no WASI host |
| WebGL 2 instead of WebGPU | Every browser | No compute shaders or storage buffers, which the renderer needs (skinning, culling, lighting) |
| A file layer by `cfg` at each call | No new module | Hundreds of `cfg` pairs; every new call is a new chance to forget |

## Decision

The web player is `wasm32-unknown-unknown` with wgpu's WebGPU backend, hosted by `crates/player-web` (wasm-bindgen). Luau and meshoptimizer's C++ are compiled with wasi-sdk's clang and linked with wasi-libc and libc++ (`scripts/web/toolchain.sh`); the page answers the few WASI calls they make (`crates/player-web/web/wasi.js`). Crates the player links read files through `axcenity_platform::fs` (std's on desktop and phones, an in-memory file system in a page) and `PathExt::fs_exists`/`fs_is_file`/`fs_is_dir`, time through `web_time::Instant`, `axcenity_platform::system_now` and `process_id`.

## Reasons

- It is the only target where both wgpu draws with WebGPU and winit has a backend.
- One file layer keeps the call sites as they were, apart from the import; desktop behavior doesn't change because there it is `std::fs`.
- `clippy.toml` names the std calls a page can't make. On desktop they are the same functions as the platform ones, so the lint runs in the web check (`scripts/check-targets.sh wasm32-unknown-unknown`, clippy with `-D clippy::disallowed_methods`), where they differ.

## Consequences

- A page has one thread: the renderer builds pipelines one at a time and packed games unpack in a loop (`cfg(target_arch = "wasm32")`). Threads need cross-origin isolation and a nightly build of std (stage W4).
- A page's files vanish on reload until saves go to browser storage (stage W3).
- No Luau code generator, no Steam, no cluster building for virtual geometry (meshoptimizer's clusterizer isn't built for the target), no Luau heap dumps (`vendor/mlua`, AXCENITY PATCH), no UDP networking.
- Browsers ship WebGPU on Windows, macOS, ChromeOS, Android and iOS; Chrome on Linux keeps it behind a flag (checked 2026-12-23).
- Revisit if Emscripten gains a WebGPU path in wgpu and winit, or if `wasm32-wasip2` gets browser bindings.

## Implementation references

- `crates/platform/src/fs.rs` (the layer and its in-memory file system, tested on desktop)
- `crates/player-web/` (the host and its page), `scripts/web/build.sh`, `scripts/web/toolchain.sh`
- `scripts/check-targets.sh` (the web check), `clippy.toml`
- Proof checked on the owner's desktop, RX 9070 XT, Chrome 159, hardware WebGPU, 2026-12-23: Hello Part drew and ran 30 s without errors
