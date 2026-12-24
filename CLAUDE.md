# Axcenity Engine

Rust 3D game engine and editor; Luau scripting. How to run it: [README.md](README.md).

## Docs

The map is [docs/README.md](docs/README.md). Open that only to find the file for this task, then open **that one file**. Do not open a topic folder, a plan, or a PRD in full. A plan or a PRD is one phase or one story, found from its headings.

When behavior changes, update the topic file. Shared history and catalogs get a file per change, never an edit in a feature PR: a changelog or wiki-history line is a new `wiki/Changelog/Entries/<date>-<slug>.md`, new interface text a new `assets/locales/changes/<slug>.json` (`strings.py add`), a release note a new `releases/unreleased/<slug>.toml` (run `cargo run -p axcenity-release -- check` before the PR: it refuses an unknown subsystem or feature); folding them in (`scripts/changelog.py fold`, `strings.py fold`) is a PR of its own ([development.md](docs/development.md#changelog-entries-and-translation-changes)). Keep each crate `CLAUDE.md` under 10 lines: what the crate is, which topic file to open, and local constraints.

## Engineering wiki

[wiki/](wiki/Home.md) is the engineering wiki (an Obsidian vault): architecture, traced workflows, decisions (ADRs), performance history and limitations. [AGENTS.md](AGENTS.md) says how to use it. In short: before a non-trivial change, read the system's wiki page and the ADRs it links (start at `wiki/Architecture/System-Inventory.md`); don't silently override an accepted ADR; after a change that alters architecture, a decision, performance or a limitation, update the wiki in the same change and run `python scripts/check-wiki.py`.

## Invariants

- `player` must not depend on `editor`, `egui` or `blocks`; it translates block scripts and graphs through `blocks-runtime`.
- `render` only consumes draw data; it must not depend on Instances or scripts.
- Instances live in a generational-ID arena; don't make an `Rc<RefCell>` tree.
- Blocks translate to Lua; there is one scripting runtime. Use Axcenity's own API names ([naming](docs/research/naming.md)); the older Roblox-style names are being renamed and stay only as deprecated aliases. Never another product's branding.
- Keep the engine cross-platform. Pin new dependencies in the workspace and check Apache-2.0-compatible licensing.
- Test projects and assets that come from outside (downloaded, copied, the user's own experiments) stay out of git: work on them in the ignored `local/` folder or outside the repo (`~/Projects/Axcenity Projects`). Commit one only when the user says to, with its source and license ([licensing](docs/project/licensing.md)). Before each commit, check `git status` for model, texture or sound files you didn't make (fixtures the engine or a script generates, or that the user made for the repo, are fine).
- Follow the [development policy](docs/development-policy.md): desktop first (Windows and Linux), no infrastructure before it's needed, local tests for significant changes. GitHub Actions runs only for release tags (CI by hand only), so local runs are the only check.

## Commands

- Player: `cargo run -p axcenity-player -- crates/samples/projects/part`
- Editor: `cargo run -p axcenity-editor -- crates/samples/projects/touched`
- Game tests: `cargo run -p axcenity-testing -- crates/samples/projects/character`
- Host and join: `cargo run -p axcenity-player -- --host crates/samples/projects/part`, then `-- --join 127.0.0.1:47800 crates/samples/projects/part`. Dedicated server: `cargo run -p axcenity-server -- crates/samples/projects/part`. Collaborate server: `cargo run -p axcenity-collab-server -- crates/samples/projects/part`
- Build: `cargo build --workspace`
- Test: `cargo nextest run --workspace` (one crate: `-p axcenity-x`). Doc tests: `cargo test --workspace --doc`
- After changing dependencies: `cargo hakari generate` ([docs/development.md](docs/development.md)), then regenerate `THIRD_PARTY_LICENSES` ([docs/project/licensing.md](docs/project/licensing.md))
- Lint: `cargo clippy --workspace --all-targets -- -D warnings`
- Format: `cargo fmt --all`

Prefer simple, idiomatic Rust. Briefly explain non-obvious Rust concepts when introducing them. Treat source and tests as authoritative when docs disagree, then update the topic file.
