---
title: Coding standards
type: guide
status: current
verified: 2026-11-11
verified_commit: 19c7179d
source: [Cargo.toml, rust-toolchain.toml]
docs: [CLAUDE.md, docs/architecture/crates.md, docs/development.md]
tags: [development, standards]
---

# Coding standards

The conventions the codebase already follows. Where they come from: the root `CLAUDE.md`, `docs/architecture/crates.md`, crate `CLAUDE.md` files, and `Cargo.toml`'s lints.

## Rust

- **Simple, idiomatic Rust.** Explain non-obvious Rust concepts briefly where you introduce them (root `CLAUDE.md`).
- **Edition 2024**, Rust **1.97.0** (pinned). `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings` must be clean (`clippy::all` warns at the workspace level, `-D` turns warnings into errors).
- **`unsafe_code = "deny"`** for the whole workspace. The only allowed `unsafe` is in `crates/script/src/debugger.rs` (Luau's step hook and reading a paused script's locals), `crates/render/src/adapters.rs` (wgpu's opt-in to its experimental ray queries, [ADR-0025](../Architecture/Architecture-Decisions/ADR-0025-Optional-Ray-Tracing-Through-Ray-Queries.md)) and `crates/render/src/pipeline_cache.rs`'s `create` (wgpu's `create_pipeline_cache`, handed only checksummed data this build wrote; Paul's decision 2026-11-29), `crates/xr/src/openxr/` (the OpenXR loader and the Vulkan handles its sessions use; decision XD4, 2026-12-07), `crates/render/src/headset.rs` (the graphics device a VR headset's OpenXR runtime makes, wrapped as a `wgpu::Device`, and its swapchain pictures; decision VD4, 2026-12-08) and `crates/player-mobile/src/android.rs` (Android's `android_main` entry point, the system log, the pipe that carries standard output and error to it, one system property read, and the JNI calls that read the window's insets; AXP2, Paul's go for mobile 2026-12-22) and `crates/player/src/ios_scene.rs` (the window's UIKit view from winit's handle and one UIKit constant, to place the window in the app's scene; same go). Keep new code safe.
- **No panics on bad input.** Loaders report errors once and carry on (`ModelError::Damaged`, `Project::problems`). `panic = "unwind"` stays on in every profile because asset loaders and editor Play recover with `catch_unwind`.
- **Errors**: `anyhow` in binaries and at the edges; typed errors where callers match on them. Script-facing errors read `path:line: message`.
- **No `HashMap` iteration into output.** Sort, or use `BTreeMap`, where order shows. `FxHashMap` for engine-keyed maps; SipHash for strings from players, files or the network.
- **Determinism where it's free**: seeded PRNGs inside the crate (never `rand` in generators), fixed-order parallel joins.
- **Print through the host's path**: the player uses `logs::line`, not `println!`; the editor's Output/Console; `log` macros elsewhere.

## Big files

A large module is **a parent file plus a folder of the same name**. The parent keeps the types and entry points; each child holds one responsibility (another `impl` block or free functions) and starts with `use super::*;`. Tests go in a `tests.rs` beside the parent (or `foo_tests.rs`). Library crates re-export moved items with `pub use` so paths don't change. The current split map is in `docs/architecture/crates.md` ("Where the big files split"). The `organize` skill treats ~1,500+ lines with several responsibilities as a split candidate; split by moving code verbatim, never "improving" it in the same step.

## Naming

- Rust: standard naming. Test names describe the behavior in a sentence (`a_second_jump_in_the_air_does_nothing`).
- Script API: Axcenity's own names (`docs/research/naming.md`; `Instance.new`, `Touched:Connect`, `task.wait`), PascalCase classes and properties, methods with `:`. **Never another product's names or branding** (no `RBX` names, logos or assets). The older Roblox-style names are being renamed in stages and stay only as deprecated aliases.
- Writing in docs and UI: plain, short sentences; say what something does.

## Dependencies

Pin every third-party crate once in `[workspace.dependencies]` with an explaining comment (what it's for, its license); check Apache-2.0 compatibility; run `cargo hakari generate`. Development-only dependencies sit behind a feature nothing else can turn on (as the editor's `engine-dev` does for its code). See [Add a dependency](../Guides/Recipes/Add-a-Dependency.md).

## Crate rules

Each crate's `CLAUDE.md` (under 10 lines) states what it is, which topic file to open, and its local constraints. Respect the forbidden edges in [System dependencies](../Architecture/System-Dependencies.md#forbidden-edges).

## Editor UI

Colors from `theme::palette(ctx)` tokens, controls from `widgets.rs`, layouts from `responsive.rs` (all in `editor-kit`) (fit a 260-point column); a `Command` for every menu item and ribbon button; route color pickers through `color_palette::edit_srgb`. See `crates/editor/CLAUDE.md` and the design-system audit.
