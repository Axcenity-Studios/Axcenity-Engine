---
description: Axcenity Engine is AI-developed. What AI writes, what Paul Janota directs and tests, and the security and verification measures taken to prevent issues.
icon: shield
---

# AI disclosure and security practices

Transparency matters for an open-source game engine. Axcenity Engine is AI-developed. This page explains what AI writes, what Paul Janota directs and tests, and the concrete engineering and security safeguards in place to prevent vulnerabilities, regressions, and licensing issues.

## How AI is used in this project

Axcenity Engine is **AI-developed**: AI coding agents (such as Claude Code, Codex, and Antigravity) write most of its code, tests, and documentation. Paul Janota, who started the engine, directs the work and tests it.

| Area | What AI does | What Paul directs and tests |
|---|---|---|
| **Engine architecture & ADRs** | Researches options, weighs trade-offs, and drafts the ADRs and plans | Picks every feature and its order, and owns every architectural decision, crate boundary, and ADR (Rust, Luau, desktop first, what stays out) |
| **Rust engine & editor code** | Writes most of the subsystems, editor UI, refactors, and bug fixes | Plays the builds on his own Windows and Linux PCs and sends back what looks or feels wrong; every change waits for him to merge it |
| **Automated tests** | Writes and runs the unit, integration, doc, and UI snapshot tests and benchmarks before a change is offered | Decides what has to be measured and on which machines, and reviews the captures and results |
| **User & developer docs** | Writes the guides, reference pages, diagrams, and the engineering wiki, checked against the code by automated documentation tests | Merges every docs change, like every code change |
| **Releases & licensing** | Prepares release notes, packaging scripts, and license checks | Final builds, release tags, dependency choices, assets, and license compliance are his calls |

## Engine development vs. games you build

Developing the engine with AI does **not** put AI models, telemetry, or cloud dependencies into Axcenity or into the games you export:

- **Exported games** (`axcenity-player`) and **dedicated servers** (`axcenity-server`) contain zero AI models, zero AI SDKs, and zero editor code.
- **Optional editor AI bridge** (`--mcp`): the editor includes an opt-in local Model Context Protocol server for developers who choose to connect their own AI assistant while editing a project. It is off by default, never included in exported games or dedicated servers, and every write it performs goes through the editor's undo history with rollback on failure.
- **No hidden network calls or training data collection**: Axcenity does not send your projects, scripts, or assets to any AI provider.

## Security and quality safeguards

Because AI-written code can introduce subtle bugs or unsafe patterns if left unchecked, Axcenity enforces multiple layers of compile-time, runtime, and process safeguards:

![Axcenity engine architecture diagram showing the single-threaded simulation frame loop and strict binary isolation between axcenity-editor, axcenity-player, and axcenity-server.](../images/engine-architecture.png)

- **Memory safety enforced at compile time**: the entire Rust workspace sets `unsafe_code = "deny"` in `Cargo.toml`, blocking `unsafe` Rust across engine crates (with a single narrowly scoped exemption in `crates/script/src/debugger.rs`).
- **Sandboxed game scripting**: both Luau scripts and visual blocks execute inside a restricted Luau VM (`crates/script`). Game scripts cannot access arbitrary OS files, spawn host processes, or open raw network sockets.
- **Strict crate and binary isolation**: architectural invariants verified by workspace structure and tests guarantee that `axcenity-player` and `axcenity-server` never depend on `axcenity-editor`, `egui`, or `axcenity-mcp`, and that the renderer (`axcenity-render`) only consumes draw data without touching scripts or instances.
- **Single-threaded arena World**: instances live in a generational-ID arena owned by one thread; background workers never mutate the World directly, preventing data races and dangling-pointer bugs.
- **Automated local verification gates**: changes are checked locally with `cargo clippy --workspace --all-targets -- -D warnings`, workspace unit and integration tests, doc tests, and automated documentation tests that verify every link, image, API symbol, and Lua code example compiles.
- **Dependency and license hygiene**: all third-party crates are version-pinned in the workspace `Cargo.toml` and `Cargo.lock`, checked for Apache-2.0-compatible licensing, and never added silently.
- **Open-source auditability**: the full source code is public under the Apache License 2.0 so anyone can inspect, audit, and build the engine from source.

> **Known limits:** Axcenity is in early alpha (`0.3.0-alpha.1`) and has not yet undergone a formal third-party security audit. Alpha installers are not yet code-signed. Do not run untrusted projects or untrusted editor plugins without reviewing their scripts first.

## Reporting security issues

If you discover a security vulnerability in the engine, networking layer, script sandbox, or editor, please report it privately rather than opening a public issue. See the repository's [SECURITY.md](https://github.com/Axcenity-Studios/Axcenity-Engine/blob/main/SECURITY.md) for reporting instructions.
