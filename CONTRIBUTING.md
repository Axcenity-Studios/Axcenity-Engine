# Contributing to Axcenity

Thank you for helping. This page says how to build the engine, what to run before you open a pull request, and how changes are reviewed.

## Before you start

- For a bug, open an issue with the bug form first, unless the fix is small and obvious.
- For a feature or a change in behaviour, open an issue with the feature form and describe the problem before the solution. Larger changes need an agreed design first, often an ADR in [wiki/Architecture/Architecture-Decisions](wiki/Architecture/Architecture-Decisions/).
- Security problems never go in a public issue: see [SECURITY.md](SECURITY.md).

## Build

[README.md](README.md#building-from-source) lists the prerequisites for Windows, macOS and Linux. Plan for 16 GB of RAM (8 GB works when you build with `-j 4`) and about 30 GB of free disk space. `rust-toolchain.toml` pins the Rust version.

## Check your change locally

GitHub Actions runs only for release tags; nothing runs on a pull request ([development policy](docs/development-policy.md)). Your own runs are the check, so run these before you ask for review:

| What | Command |
|---|---|
| Format | `cargo fmt --all` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Tests | `cargo nextest run --workspace` (one crate: `-p axcenity-x`) |
| Doc tests | `cargo test --workspace --doc` |
| After changing dependencies | `cargo hakari generate` ([docs/development.md](docs/development.md)) |
| Everything above, plus the platform checks | `scripts/check-platform.sh` (Linux, macOS) or `scripts/check-platform.ps1` (Windows) |

Some tests are known to fail under load: [docs/development/known-test-failures.md](docs/development/known-test-failures.md). Treat any other failure as caused by your change until shown otherwise.

In the pull request, **say what you ran and on which operating system**.

## How the code is organised

- [docs/README.md](docs/README.md) is the map of the engineering docs; [docs/architecture/crates.md](docs/architecture/crates.md) says which crate owns what and what it may depend on.
- [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md) hold the rules every change follows, for people and coding agents alike: the invariants (the player has no editor code, the renderer only takes draw data, Instances live in an arena, one scripting runtime), dependency pinning and licensing, and Axcenity's own API names.
- The [engineering wiki](wiki/Home.md) records the architecture and its decisions. Before a non-trivial change, read the system's wiki page and the ADRs it links. Don't silently override an accepted ADR. When a change alters the architecture, a decision, performance or a known limitation, update the wiki in the same pull request and run `python3 scripts/check-wiki.py`.
- When behaviour changes, update its topic file under `docs/`. User-facing changes also get a release note in `releases/unreleased/` ([releases/README.md](releases/README.md)).

## Pull requests

- Keep each pull request to one change. Small ones are reviewed faster.
- Fill in the pull request template.
- New dependencies are pinned in the workspace's `Cargo.toml` and must have an Apache-2.0-compatible licence.
- If an AI tool wrote a substantial part of the change, say so in the pull request. You are still responsible for every line.

## Licence

Axcenity is licensed under the [Apache License 2.0](LICENSE). Unless you say otherwise, any contribution you submit is under the same licence, as section 5 of the licence states. Don't submit code or assets you don't have the right to license this way.

"Axcenity" and its logos are the project's names and marks. The licence doesn't grant permission to use them (section 6), beyond describing where your work came from.

## Conduct

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
