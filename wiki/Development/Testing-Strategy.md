---
title: Testing strategy
type: guide
status: current
verified: 2026-11-11
verified_commit: 19c7179d
source: [.config/nextest.toml, crates/testing/src/game.rs, crates/testing/src/runner.lua, crates/player/src/tests.rs, scripts/check-platform.ps1]
docs: [docs/development.md, docs/project/game-tests.md, docs/development-policy.md, .claude/skills/implement/references/verification.md]
tags: [development, testing]
---

# Testing strategy

Testing is **local**: GitHub Actions runs only for release tags and CI only by hand ([ADR-0011](../Architecture/Architecture-Decisions/ADR-0011-Desktop-First-Local-Verification.md), [ADR-0018](../Architecture/Architecture-Decisions/ADR-0018-Actions-For-Release-Tags-Only.md)). A significant change to `core`, the frame schedule, physics, scripting, asset loading, rendering, networking, or anything a game can observe adds or updates tests in the same change and runs them. The pull request says what ran and on which OS.

## Layers of tests

| Layer | Where | Runs with |
|---|---|---|
| Unit tests | `#[test]` beside the code (`foo_tests.rs`, `tests.rs`) in every crate; about 3,150 | `cargo nextest run --workspace` |
| Real-path integration | Player tests stepping loaded samples (`crates/samples/projects/`, from `crates/player/src/*_tests.rs`), scripts through the real runtime, block scripts translated and run, projects saved and reloaded | same |
| GPU and image tests | `render` and `player` (`gpu` test group, max 8 at once); `every_example_renders` compares `graphics` with `reference.png` per preset; with no adapter they skip, unless `AXCENITY_REQUIRE_GPU=1` (set by `scripts/check-platform.*`) makes them fail (EA08-3) | same (needs a GPU) |
| Editor drawing tests | egui harness with `theme::test_context()`; PNGs to `AXCENITY_SNAPSHOTS` for inspection | same |
| Golden and drift tests | Frame order (`sim/src/golden.rs`), definitions file up to date, frame-loop doc table, example round trips | same |
| Game tests | `tests/**/*.spec.lua` in projects, each `it` in a fresh headless `TestGame` | `axcenity-test <project>` (JUnit with `--junit`), editor Tests panel |
| Headless server | `crates/server/tests/headless.rs` runs the real binary | nextest; `check-platform` with no display |
| Benchmarks and micro-benchmarks | `#[ignore]` tests and `--bench` | [Benchmarking](../Performance/Benchmarking.md) |
| Platform check | Everything above plus format, the workspace-hack check, clippy, doc tests (the same steps as `ci.yml`; the player's forbidden crates in `scripts/player-forbidden-deps.txt`), `axcenity-test crates/samples/projects/character`, headless server | `scripts/check-platform.sh` / `.ps1` |
| Packages | Installers, Build Game per OS | `python3 scripts/check-packages.py` |
| By hand | LAN between two computers; feel and visuals | Documented per phase in the plans' "Open checks" |

## The order to run checks

```text
cargo fmt --all
cargo nextest run -p <changed crate> [test name]
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace          # add --no-fail-fast with cargo test
cargo test --workspace --doc
```

After a dependency change, `cargo hakari generate` first. After a script API change, regenerate definitions (`cargo run -p axcenity-script --bin lua-definitions`).

## Writing good tests

- Drive the **real path** (the host stepping a loaded example, Lua through the runtime) rather than a mock.
- Name the test after the behavior, so a plan criterion can cite it.
- For caches and fast paths, prove equivalence with the slow path (randomized where possible).
- For parallel code, prove the output doesn't depend on thread count.
- Never pass `std::env::temp_dir()` itself to `Assets::new` in a test (it scans the whole temp folder); use a fresh subfolder.
- Keep single tests short; nextest marks a test SLOW after 30 s and kills it after 2 minutes.
- Write drawing tests to pass under plain `cargo test` too: a test thread has a 2 MB stack (wrap a deep frame in `with_big_stack`), and layout tests that read widget rectangles need `ctx.enable_accesskit()`.

## Without nextest

nextest runs each test in its own process. Plain `cargo test` runs a crate's tests in one process, and the editor, render and player binaries then grow past 13 GB, which a 15 GB machine kills (QA audit 2026-11-27, QA-019; not a product leak). Where nextest can't be installed, run those three crates one test per process: list them with `--list --format terse`, then run each with `--exact` a few at a time (`docs/research/qa-audit/run-each.sh`).

## Known noise

Some tests are flaky under GPU contention (`every_example_renders` occasionally returns a black frame and passes on rerun) and tests with a time limit are ten times looser under full load: `cargo nextest run --workspace --profile timing` holds them to their real limits, one at a time (`axcenity_core::bench::timing_budget`, R22.6). The current list is `docs/development/known-test-failures.md`, with each test's QA ID, reason and owner (nextest retries the load-only ones); treat any other failure as caused by your change until shown otherwise. Plan criteria are ticked only when a passing test or an inspected screenshot proves them.
