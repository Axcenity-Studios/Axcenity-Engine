# EA08: Performance, testing and reliability

Agent 08, audit of 2026-12-01, repo at main `6044416` (read only; nothing compiled or run). Counts come from grep and `cargo metadata` over `crates/`. The counting scripts were throwaway and are not kept. Where a finding belongs to a performance initiative item (PI-*), it says so and does not repeat that item.

## Summary

The tools for measuring performance are excellent, well ahead of what an engine this young usually has: `core::bench` with 1% and 0.1% lows, per-pass GPU timestamps, one report format shared by every host (`perf-report`), a per-machine regression check (`axcenity-bench-check`), generated stress scenes at three sizes, a 4 × 4 km streaming world, headless bots, and cross-engine comparisons on real hardware (Desert Homestead against Unity HDRP and UE 5.9). The runtime crates also handle errors carefully: outside tests, `net` has 12 `unwrap`/`expect` calls in 11.3k lines and `server` has 0. The weakness is that measurement is not **enforced**, so it does not protect anything automatically:

1. **The regression gate barely covers the current machine and judges only medians.** On the Fedora desktop the owner now uses, 34 of the 42 gate runs have no baseline, and the stored baselines come from 2026-11-11 or from an uncommitted working tree. Worst frames, 1% lows and memory are recorded but never fail the check, and its 10% tolerance cannot see the initiative's 3% regressions (EA08-1, EA08-2).
2. **A green test run proves less than it appears to.** 345 GPU tests pass without testing anything when no adapter exists. The list of tests known to fail lives in agents' memory rather than in the repo. The QA audit found `main` with 15 failing tests and 1 timeout. A release tag runs no workspace tests (EA08-3, EA08-4).
3. **Crashes leave little to go on.** Only the player has a panic hook, and it records no backtrace. The editor ships as a Windows GUI-subsystem program with no log file and no panic hook, so a release editor crash on Windows records nothing. No code handles wgpu device loss or uncaptured errors (EA08-7).

Validation across platforms and GPUs is in practice one Linux machine with one AMD GPU (EA08-14). The public performance claims (XB10k "5.14 ms against Unity's 3.11") are on real hardware, not lavapipe, but they date from PR #94 on 2026-11-11 and are stale (EA08-15).

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Frame step timing, pacing statistics (average, median, 1%/0.1% lows, p99, spread) | 1 | `crates/core/src/bench.rs`, `crates/sim/src/steps.rs` | Same step names on every host (`docs/benchmarks.md:163`) |
| GPU per-pass timers | 1 | `crates/render/src/renderer/gpu_timer.rs`, matrix `docs/research/performance-initiative/matrix.md:22` | 15 passes, per cascade, no stalls |
| CPU sections of the render thread | 1 | `crates/render/src/renderer/cpu_timer.rs` | 15 `CpuSection`s; `RayCpuStep` breakdown |
| Tracy spans (`profiling` crate) | 2 | 18 `profiling::scope/function` sites in total; `finish_frame!` only in player, server and testing (`crates/player/src/lib.rs:1822`) | None in render, assets or anim; the editor has no frame mark (EA08-12) |
| Perf reports and comparison (PI-2/2b) | 1 | `crates/perf-report/src/lib.rs:36-42`, `crates/editor/src/profiler/capture.rs` | 3% / 5% / 5% thresholds; machine, GPU and commit recorded |
| Regression gate `axcenity-bench-check` | 2 | `crates/testing/src/bench_check.rs`, `benchmarks/baselines.json` | Run by hand, median only, sparse baselines (EA08-1, EA08-2) |
| Representative workloads | 2 | S10k `crates/testing/src/s10k.rs`, crowd, streaming world, stress `crates/testing/src/stress.rs`, showcase, owner's projects | Realistic scenes (Homestead, Overgrown Street, Farmhouse) exist only on the owner's PC (EA08-13) |
| Cross-engine benches | 1 | `benchmarks/cross-engine/homestead/results.md`, `benchmarks/cross-engine/results.md` | Careful method; one machine (EA08-14) |
| Server and bot scaling | 1 | `crates/server/src/bots/main.rs`, `crates/server/tests/operations.rs`, `scripts/net-scale.py` | Churn, flood, junk and cheat modes; loopback only (a LAN run is G13) |
| Startup timing | 2 | `first_frame_ms` and `assets_ms` judged at 30% in bench-check (`benchmarks/baselines.json:669`); PI-3 pipeline cache | Player only; editor startup and project open are not measured (EA08-11) |
| Memory tracking | 2 | Profiler Memory tab, `perf-report` memory, server `--stats` | Not judged by the gate; allocation rate waits on PI matrix row `matrix.md:21` |
| Editor responsiveness | 2 | `AXCENITY_FRAME_LOG` (`docs/benchmarks.md:78`), `crates/editor/src/ui_cost_tests.rs` (ignored) | Only `s10k-editor-play` is gated, and it skips egui and the viewport (EA08-11) |
| Unit and integration tests | 2 | 6,357 `#[test]` attributes in 1,013 files across 53 packages | Uneven density, no coverage measurement (EA08-9) |
| Golden images | 2 | 6 `reference*.png`; `crates/player/src/tests.rs:1030,1052` | Average-per-channel tolerance of 6.0 (EA08-17) |
| Golden frame order, drift tests | 1 | `crates/sim/src/golden.rs` | |
| Game test runner (`*.spec.lua`, JUnit) | 1 | `crates/testing/src/junit.rs`, `crates/testing/src/game.rs` | 4 spec files in the repo |
| nextest configuration | 1 | `.config/nextest.toml` | Timeouts, GPU group limited to 8, slow tests started first |
| Local CI equivalent | 2 | `scripts/check-platform.sh`, `scripts/check-platform.ps1` | Has drifted from `ci.yml` (EA08-5); no record of runs (EA08-4) |
| GitHub Actions | 1 (policy) | `.github/workflows/ci.yml:6-7` (manual only), `release.yml` | Release runs only the release tool's tests and a `--version` smoke test (`release.yml:86-87,243`) |
| Updater and release tests | 1 | `crates/updater/tests/end_to_end.rs`, `crates/updater/tests/real_binary.rs`, 26 + 53 tests | Rollback, resume, bad signatures and path traversal are all covered |
| Crash reporting | 2 | `crates/player/src/logs.rs:175`, `crates/player/src/lib.rs:209` | Player only (EA08-7) |
| Panic containment | 1 | `crates/editor/src/play.rs:1405`, `crates/assets/src/model.rs:1217`, `crates/assets/src/loading.rs:379`, `crates/editor/src/app/mcp.rs:501` | Play, asset loaders and MCP survive panics; `panic = "unwind"` in every profile |
| Error-handling discipline (runtime crates) | 1 | See EA08-8 | Very few `unwrap`s outside tests |
| Network input robustness | 2 | `crates/server/tests/operations.rs:209` (junk), `crates/collab/src/wire_fuzz_tests.rs` | `net`'s decoders get no randomized input (EA08-10) |
| Cross-platform validation | 4 | `docs/benchmarks.md:100-105`, `benchmarks/baselines.json:4-6` | Linux with an AMD GPU only (EA08-14) |

## Findings

### EA08-1: The regression gate has baselines for only 8 of 42 runs on the owner's current machine

- **Status**: 2
- **Evidence**:
  - `benchmarks/baselines.json:236` lists 42 runs.
  - Machine `desktop-9950x3d-fedora` (`:61-63`) holds 8 results, all Homestead, and its baseline commit is "a9370a3b + the uncommitted rendering audit of 2026-11-25".
  - Machine `desktop-9950x3d` (Windows, `:4-6`) holds 12 results at `15965da` (about 2026-11-11).
  - 22 runs (every `showcase-*`, `crowd-*`, `streaming-*` and `s10k-server-8-players`) have no baseline on any machine.
  - A run without a baseline prints `new` and cannot fail (`crates/testing/src/bench_check.rs:185-191`).
  - The matrix still gives the gate status 1 and lists crowd, streaming and showcase as covered (`docs/research/performance-initiative/matrix.md:30`).
- **Impact**: On the machine where development now happens, S10k, crowd, streaming, server replication and the showcase can regress by any amount and the check still exits 0. Because one baseline was recorded on an uncommitted tree, nobody can reproduce it.
- **Recommendation**: Record the Fedora machine's numbers for every run at a clean commit. Make `bench-check` exit 2 on a run with no baseline unless `--allow-new` is passed. Make `--update` refuse to record from a dirty tree (`git status --porcelain` not empty).
- **Acceptance criteria**: `bench-check --machine desktop-9950x3d-fedora` prints no `new` rows. Every machine's `commit` field is a plain sha. Before a release tag, the gate's baseline is at most 14 days old (the `axcenity-release check` warns otherwise).
- **Priority / size**: P1 / S
- **Extends**: PI-2/PI-2b (regression detection), PI-8 (stress scenes are not in `runs` either)
- **Compares**: Unreal's PerfReportTool and Unity's Performance Testing Extension both store baselines per platform with build ids.

### EA08-2: The gate judges medians only

- **Status**: 2
- **Evidence**:
  - `Measured` holds frame, first frame, assets, GPU and as-shown medians only (`bench_check.rs:46-56`).
  - The 1% low is printed with the note "too noisy to fail a check on" (`bench_check.rs:211-213`).
  - There is no worst frame, p99, hitch count or memory.
  - The frame tolerance is 10% (`baselines.json:669`), while the initiative defines a regression as 3% median, 5% low or 5% memory (`perf-report/src/lib.rs:36-42`, `docs/benchmarks.md:203`).
  - Known hitches exist that a median cannot show: 30 to 62 ms first-sight upload stalls at Homestead tour cuts (`matrix.md:142`), and teleport spikes (PI-7).
- **Impact**: The regressions players feel most (stutter, spikes, memory growth) never fail the gate. A real 3 to 9% regression passes.
- **Recommendation**:
  - Add judged readings for p99 frame, hitch count and process memory at the end of the run.
  - Add an A/B mode, `bench-check --ab <other target dir>`, that interleaves N runs of two builds and reports the median of the paired differences with a bootstrap 95% interval. The docs already ask for this alternation by hand (`bench_check.rs:283`).
- **Acceptance criteria**:
  - p99 is judged at 15% tolerance.
  - Hitches, counted as frames over 2× the median, fail when there are at least 3 more and at least 50% more than the baseline.
  - Memory fails at +5%.
  - With a synthetic `AXCENITY_BENCH_SLEEP_US` that adds 3% to every frame, `--ab` flags the slower build in at least 4 of 5 trials on the pinned desktop.
- **Priority / size**: P1 / M
- **Extends**: PI-2b, PI-7 (worst-frame priority)
- **Compares**: Unity Performance Testing reports percentiles. Unreal's CSV profiler gates on hitch counts per minute.

### EA08-3: 345 GPU tests pass silently when no adapter is found

- **Status**: 3
- **Evidence**:
  - 345 test sites use `let Some((device, queue)) = test_device()/test_gpu() else { return; }`: 310 in `render`, 20 in `player`, 13 in `editor`, 2 in `editor-benchmark`. For example `crates/render/src/renderer/tests/grass.rs:138-140` and `crates/player/src/tests.rs` `test_gpu`.
  - They print "skipped" to captured output, and nextest reports PASS.
  - `ci.yml` installs no software Vulkan driver on Ubuntu (`ci.yml:47-52`), so on its Linux runner these tests verify nothing.
- **Impact**: "Every test passes" on a machine without a working adapter (a headless box, a broken driver, CI) hides the whole render suite. That includes `every_example_renders`, the only golden-image check.
- **Recommendation**: Add `AXCENITY_REQUIRE_GPU=1`, which makes the shared `test_device`/`test_gpu` helpers panic instead of returning. Set it in `check-platform.sh/.ps1` and `ci.yml`, and install `mesa-vulkan-drivers` in the CI Linux job. Also print a count of skips at the end of the run, for example through a `gpu_skipped` marker file.
- **Acceptance criteria**: With the variable set and no adapter, the 345 tests fail. `check-platform` summaries show "GPU tests: N ran, 0 skipped".
- **Priority / size**: P1 / S
- **Extends**: NEW (QA audit follow-up; related to deferred M10)

### EA08-4: Only local runs verify anything, yet `main` goes red unnoticed and releases run no tests

- **Status**: 3
- **Evidence**:
  - A QA run on the owner's Linux computer found `main` with "5,667 run, 15 failed, 1 timed out" (`docs/research/qa-audit/progress.md:24`).
  - QA-025, QA-028 and QA-029 are still open (`docs/research/qa-audit/findings.md:31,34,35`).
  - The list of tests known to fail is "in the project memory note" (`wiki/Development/Testing-Strategy.md:60`; `.claude/skills/implement/references/verification.md:19`), which is not in the repo.
  - `every_tutorial_sample_opens_and_plays_in_the_editor` has failed in the cloud for many PRs (`docs/research/usability/verification.md:34`).
  - `release.yml` runs only `cargo test -p axcenity-release` (`:86-87`) and a `--version` smoke test (`:243`).
  - The pre-release platform check is a manual step (`docs/project/releases.md:65`) and leaves no record: `target/platform-check-<os>.txt` is not committed (`scripts/check-platform.sh:58-63`).
- **Impact**: "Green" means nothing measurable, so every contributor rediscovers which failures are "known". A tag can ship a build whose tests fail.
- **Recommendation**:
  - Keep ADR-0018: no per-push CI.
  - (a) Keep the quarantine list in the repo, in `.config/nextest.toml` as a `default-filter` or a named `[profile.default]` exclusion, with each entry tagged by its QA ID.
  - (b) In `release.yml`'s Linux validate job, which is allowed because it runs only on release tags, run `cargo nextest run --workspace --profile ci` with lavapipe and `AXCENITY_REQUIRE_GPU=1`. Use `gpu` `max-threads=2`, since QA-019 measured 1.6–3 GB per render test on lavapipe.
  - (c) Optionally, have `axcenity-release check --tag` require a committed `releases/verification/<version>.md` containing both platform-check summaries for the tagged sha.
- **Acceptance criteria**: `cargo nextest run --workspace` on the Fedora desktop shows 0 failures outside the quarantine. The quarantine has at most 5 entries, each with a QA ID. A release tag whose tests fail stops before `build`.
- **Priority / size**: P1 / S–M
- **Extends**: QA-025/028/029 follow-up; M10 (deferred) within the policy's release-tag scope. Paul decides (b).
- **Compares**: Godot and Bevy run the full suite per PR. Here the cheapest equivalent consistent with policy is per release.

### EA08-5: The local CI equivalent has drifted from `ci.yml`

- **Status**: 2
- **Evidence**:
  - `check-platform.sh:50-56` has no `cargo fmt --check` and no `cargo hakari generate --diff`, both of which `ci.yml` runs (`:13-37`).
  - The player-has-no-editor-code grep lists 13 crates locally (`check-platform.sh:35`, `check-platform.ps1:32`) but 6 in `ci.yml:63` (missing cook, convert, openusd, toolbox, mcp, rmcp and intel_tex_2).
  - No pre-push hook or "quick" script exists.
- **Impact**: The documented "same checks as CI" are not the same. A manual `ci.yml` run would pass a player that links `axcenity-cook` or `rmcp`.
- **Recommendation**: Keep the forbidden crates in one file (`scripts/player-forbidden-deps.txt`) read by all three. Add fmt and hakari steps to both scripts, skipped with a note when the tool is missing. Offer an opt-in `scripts/check-quick.sh` that runs fmt, clippy and nextest on `rdeps` of the changed crates.
- **Acceptance criteria**: All three checks fail on the same dependency added to the player. `check-platform` fails on an unformatted file.
- **Priority / size**: P2 / S
- **Extends**: NEW (ADR-0011 / ADR-0018 tooling)

### EA08-6: Three classes of flaky test

- **Status**: 4
- **Evidence**:
  - **Wall-clock assertions in the default (debug) suite**: `crates/mesh_edit/src/sculpt_tests.rs:550,611-612` (500k-triangle sculpt under 33 ms), `crates/editor/src/script_completion/tests.rs:177` (< 250 ms), `crates/editor/src/app/files/reload_tests.rs:104,121,231` (< 1 s), `crates/editor/src/app/play_tests.rs:91`, `crates/editor/src/app/model_studio_tests.rs:91`.
  - **Fixed ports in Linux's ephemeral range**: 90 port literals in test files, for example `crates/net/src/tests.rs:649-652` (47932/47933). `/proc/sys/net/ipv4/ip_local_port_range` is 32768–60999, so any outgoing socket in a parallel test can take these ports. This is the class QA-029 and QA-026 belong to. A "pick a free port, bind later" helper also exists (`crates/collab/src/handoff_tests.rs:40`, `crates/editor/src/app/collab_handoff_tests.rs:25`).
  - **GPU contention**: QA-028 and `every_example_renders` (`Testing-Strategy.md:60`).
- **Impact**: Under nextest's full parallel load these fail at random, which teaches contributors to ignore failures. That is the opposite of what the local-only policy needs.
- **Recommendation**:
  - Turn wall-clock budgets into ignored measurements feeding the gate (EA08-16), or assert on work counts instead (chunks touched, triangles rebuilt).
  - Make net and collab tests bind port 0 and pass the bound address to the peer (`HostSocket` already supports port 0 per QA-026).
  - Give the remaining sensitive tests a nextest `test-group` with `max-threads = 1`.
- **Acceptance criteria**: A source-scan test finds no non-ignored test asserting `elapsed() <` a budget under 5 s. No test uses a hard-coded port in 32768–60999. 10 consecutive `cargo nextest run --workspace` runs on the Fedora desktop show 0 failures outside the quarantine.
- **Priority / size**: P2 / M
- **Extends**: QA-025/028/029 follow-up

### EA08-7: Crash reporting covers the player only, with no backtrace; the editor and server have none

- **Status**: 2
- **Evidence**:
  - **Player**: the panic hook writes the message and location to `logs/latest.log` and keeps 4 earlier logs (`crates/player/src/logs.rs:1-10,173-190`). There is no `Backtrace`: `grep Backtrace` finds nothing outside tests. The entry carries no version, commit or GPU.
  - **Editor**: `windows_subsystem = "windows"` in release (`crates/editor/src/main.rs:13`), `env_logger` writing to stderr only (`:232`), and no panic hook.
  - **Server**: logs to stderr only (`crates/server/src/main.rs:286`) and has no hook.
  - No minidumps.
  - `grep on_uncaptured_error|device_lost` finds nothing, so a driver reset or validation error takes wgpu's default panic or hang.
  - AutoRecover protects the work itself (`crates/editor/src/app/autorecover.rs:1`).
- **Impact**: A crash of the release editor on Windows, the primary platform, leaves no trace at all. Bug reports from players carry only `file:line`, with no stack.
- **Recommendation**:
  - Move `logs.rs` into a shared crate (for example `release` or `platform`) and install it in the editor and server too.
  - Make the hook capture `std::backtrace::Backtrace::force_capture()`. Line tables are kept in `--release`, but `dist` strips debug info (`docs/development.md:84-85`), so keep a separate symbols file per release.
  - Add a header with version, commit, OS, GPU, driver and graphics preset (data `perf-report::machine` already reads).
  - Register `device.on_uncaptured_error` to log and continue where possible, and a device-lost callback that saves the log and shows the crash message.
  - Keep everything local: no upload (R19 / 7.5 analytics stays research-only).
- **Acceptance criteria**: A forced panic in each of the editor, player and server writes `logs/crash-<time>.txt` with a symbolized backtrace of at least 5 frames, version and GPU (one test per host). A release editor on Windows shows a dialog that names the file. An injected device loss produces a log entry and an exit within 5 s, never a hang.
- **Priority / size**: P1 / M
- **Extends**: NEW; it is the local prerequisite of competitive roadmap 7.5 "Crash reporting" (R19)
- **Compares**: Unity writes `Editor.log` and `Player.log` plus a crash handler with dumps. Unreal has CrashReportClient and minidumps. Godot prints a backtrace to `godot.log`.

### EA08-8: Error handling in the runtime crates is disciplined

- **Status**: 1
- **Evidence**: `unwrap`/`expect`/`panic!` counts outside test modules:

  | Crate | Non-test lines | unwrap | expect | panic! |
  |---|---|---|---|---|
  | `net` | 11.3k | 4 | 8 | 0 |
  | `server` | 2.4k | 0 | 0 | 0 |
  | `player` | 4.3k | 0 | 7 | 1 |
  | `editor` | 181k | 6 | 221 | 1 |
  | `script` | 38k | 0 | 79 | 0 |
  | `collab` | 11k | 0 | 47 | 0 |

  The `net` unwraps are on fixed-size slices after length checks (`crates/net/src/motion.rs:165-184`). The workspace denies `unsafe_code` (`Cargo.toml:305`).
- **Impact**: This is a strength. Most `expect`s state an invariant.
- **Recommendation**: Lock it in cheaply: `#![cfg_attr(not(test), deny(clippy::unwrap_used))]` in `net`, `server`, `relay`, `collab-server`, `player` and `updater`, whose counts are near zero today.
- **Acceptance criteria**: Clippy passes with the lint in those 6 crates.
- **Priority / size**: P3 / S
- **Extends**: NEW

### EA08-9: Test coverage is never measured, and some crates are thinly tested

- **Status**: 6 (measurement) / 2 (tests)
- **Evidence**:
  - No `llvm-cov`, `tarpaulin` or `grcov` anywhere in the docs or config.
  - Tests per 1,000 lines (test code included):

    | Crate | Lines | Tests | Per 1k lines |
    |---|---|---|---|
    | `blocks-runtime` | 13.6k | 21 | 1.5 |
    | `editor-ui-designer` | 15.3k | 53 | 3.5 |
    | `editor-node-graph` | 3.0k | 12 | 4.0 |
    | `gameplay` | 10.1k | 41 | 4.1 |
    | `editor-model-studio` | 16.1k | 70 | 4.3 |
    | `relay` | 1.3k | 6 | 4.8 |
    | `collab-server` | 1.0k | 6 | 5.8 |
    | `physics` (for comparison) | | | 12.7 |
    | `project` (for comparison) | | | 10.3 |

  - In `gameplay`, `humanoid.rs` has 1,092 lines and 2 dedicated tests (`humanoid_tests.rs`), and `quest.rs` has 546 lines and none. `blocks-runtime`'s translator is tested from `blocks` (`crates/blocks/src/tests.rs:1553,1577`), so `nextest -p axcenity-blocks-runtime` misses it.
  - Some of this code is exercised through `player` and `script` real-path tests, but nobody can say how much.
- **Recommendation**: Run `cargo llvm-cov nextest -p <crate>` by hand once a month, crate by crate to stay within memory, and keep a table in `wiki/Development/Testing-Strategy.md`. No gate in CI.
- **Acceptance criteria**: A coverage table exists. Line coverage is at least 60% for `core`, `net`, `script`, `physics`, `project`, `save`, `updater`, `relay` and `collab-server`, and at least 40% for `gameplay`, `blocks-runtime` (counting tests from `blocks`), `editor-ui-designer`, `editor-model-studio` and `editor-node-graph`. Each crate under its floor gets a QA ID.
- **Priority / size**: P2 / S
- **Extends**: NEW

### EA08-10: `net`'s message decoders get no randomized input

- **Status**: 2
- **Evidence**:
  - `collab` has seeded fuzz loops (`crates/collab/src/wire_fuzz_tests.rs:6`).
  - The server rejects junk connections at system level (`crates/server/tests/operations.rs:209`).
  - `net` has 12 decode sites (`from_bytes`, postcard and serde decodes) and no garbage, truncation or mutation loops.
- **Recommendation**: Reuse collab's xorshift pattern for handshake, motion, replication, streaming and replay decoders.
- **Acceptance criteria**: 100k mutated and truncated messages per decoder, no panic, under 2 s per decoder in debug.
- **Priority / size**: P2 / S
- **Extends**: NEW (route to the networking specialist; M11/MP3 area)

### EA08-11: Editor responsiveness and startup are outside the gate

- **Status**: 2
- **Evidence**:
  - The only editor run is `s10k-editor-play`, through `bench_project_play`. It steps a `Session` without egui or the viewport (`crates/editor/src/play/tests.rs:983-1003`).
  - The whole-editor frame is measured only by hand (`AXCENITY_FRAME_LOG`, `docs/benchmarks.md:78`).
  - The UI cost tests are ignored micro-measurements (`crates/editor/src/ui_cost_tests.rs:1-4`).
  - Nothing measures editor launch, project open, entering Play, save or undo on a big world.
- **Impact**: The editor is the product's main surface and its largest crate (181k non-test lines). Its regressions are found only by feel.
- **Recommendation**: Add bench-check hosts for `editor-open`, `editor-idle` (whole frame including viewport GPU, at the owner's 1996 × 998) and `editor-play-enter`. They drive the real `EditorApp` like the existing editor tests, plus `--frames` for the windowed idle case.
- **Acceptance criteria** (release build, pinned Fedora desktop): open S10k ≤ 1.5 s; idle whole-editor frame on Homestead ≤ 16.7 ms (p99 ≤ 25 ms); Play-enter on S10k ≤ 1.0 s; save S10k ≤ 0.5 s. All four are judged by the gate.
- **Priority / size**: P2 / M
- **Extends**: PI-2 (editor side), PI-15 for the desktop runs
- **Compares**: Roblox Studio and Unity both track editor-open and enter-Play time as headline metrics.

### EA08-12: Tracy instrumentation is too sparse to explain hitches

- **Status**: 2
- **Evidence**:
  - 18 spans in the whole workspace: physics 4, scene 4, script 3, net 2, and 1 each in editor, player, server, sim and testing. `render`, `assets`, `anim` and the upload thread have 0.
  - The editor never calls `profiling::finish_frame!`. Only `crates/player/src/lib.rs:1822`, `crates/server/src/main.rs:462` and `crates/testing/src/game.rs:165` do.
  - No worker thread is registered with Tracy (no `register_thread`).
  - The matrix rates worker utilization and contention at status 3 (`matrix.md:20`).
- **Recommendation**: Wrap each `CpuSection` and `RayCpuStep` in a span (they are already timed), and add spans for asset decode and upload, cooking, and the navmesh worker. Name the threads of rayon, physics, loading and upload. Add a frame mark to the editor.
- **Acceptance criteria**: A Tracy capture of the Homestead tour attributes each 30–62 ms tour-cut stall (`matrix.md:142`) to a named span on a named thread. Overhead with the feature off stays 0 (it compiles out).
- **Priority / size**: P2 / S
- **Extends**: PI-0 matrix row "Worker-thread utilization" (`matrix.md:20`)

### EA08-13: The representative scenes are private and partly ungated

- **Status**: 2
- **Evidence**:
  - `project:<name>` runs copy the owner's projects from `AXCENITY_PROJECTS` and are skipped when missing (`bench_check.rs:146-152`; `docs/benchmarks.md:133`).
  - Overgrown Street is the initiative's worst case: frame thread 27.5–28 ms (`benchmark-requests.md`, R16). It is not in `runs` at all.
  - A contributor without the owner's projects gets only generated scenes (S10k, crowd, streaming, stress), which are primitive-heavy.
  - The server bots walk with made-up input on loopback (`crates/server/src/bots/main.rs:1-20`). G13 plans the real LAN run.
- **Recommendation**:
  - Add `project:Overgrown Street` runs (spawn, standing and moving) to `runs`.
  - Add `axcenity-test --make-forest` built only from repo assets: procedural trees (`crates/procedural`), terrain, a grass layer, about 10k foliage items and a camera tour. Anyone can then reproduce a realistic GPU and frame-thread load.
  - Store a content hash of each owner project with its baseline, so a changed project is detected instead of noted by hand under `known`.
- **Acceptance criteria**: `--make-forest` reaches at least 50% of Homestead's draw calls and items drawn. Bench-check reports "project changed since baseline" when the hash differs.
- **Priority / size**: P2 / M
- **Extends**: PI-8 (stress scenes), PI-15

### EA08-14: Performance and pacing are validated on one OS and one GPU vendor

- **Status**: 4
- **Evidence**:
  - The Windows baselines are at `15965da`, about 2026-11-11 (`baselines.json:6`).
  - Frame pacing (ADR-0052) has been run on Linux under Wayland only. X11, Windows and macOS are all "Not run" (`docs/benchmarks.md:84,100-105`).
  - Every desktop number is from a Ryzen 9950X3D with an RX 9070 XT on RADV (`baselines.json:61-63`, `homestead/results.md:3`). No NVIDIA or Intel GPU appears anywhere.
  - `wiki/Architecture/Platform-Support.md:16` says Windows is "Verified on changes? Yes", but no record of a run exists.
- **Impact**: The primary platform's frame pacing and DX12 path ship unmeasured, and vendor-specific driver costs (the PI-3 pipeline cache, ray tracing BLAS builds) are unknown.
- **Recommendation**: Treat this as a release gate, not a continuous one. Before each tagged release, run the Windows bench-check and the ADR-0052 table on Windows 11. Accept community `--bench-report` JSON from NVIDIA and Intel machines into `benchmarks/results/`, so cross-vendor data accumulates without new infrastructure.
- **Acceptance criteria**: For each release, the Windows baseline is at most 14 days old, the ADR-0052 Windows row is filled in, and at least one NVIDIA and one Intel or integrated GPU report is in `benchmarks/results/`.
- **Priority / size**: P1 / M (mostly the owner's time)
- **Extends**: AXP thread (AXP1+), PI-15

### EA08-15: The public performance claims are stale

- **Status**: 2
- **Evidence**:
  - `docs/research/engine-comparison.md:14,162-173`: "5.1 ms against Unity's 3.1 ms", re-timed "on main b3297ca, PR #94" (about 2026-11-11). Main is now around #575, after PI-16 and PI-17 changed exactly the draw-list and physics-sync costs that the claim splits into.
  - `:193`: "has not been tested on large open worlds", although the streaming world, PI-13 and Homestead now exist.
  - `:7`: "447k lines in 28 crates … 3,106 passing tests" (now 53 packages and 6,357 test attributes).
  - The XB10k and Homestead numbers are from real desktop hardware, not lavapipe, which is good. The lavapipe numbers in `docs/benchmarks.md:205` ("Baseline") are labelled as "no GPU" numbers. That labelling is correct and should become the rule for every claim.
- **Recommendation**: Every performance number in `engine-comparison.md` and `wiki/Performance/*` carries a date, commit, machine label and "cloud (lavapipe)" or "desktop". Extend `scripts/check-wiki.py` to flag performance pages whose `verified:` date is more than 30 days old. Re-time XB10k with each release's bench-check pass.
- **Acceptance criteria**: `check-wiki.py` reports 0 stale performance pages at release time. The comparison doc's numbers carry a commit no more than one release old.
- **Priority / size**: P2 / S
- **Extends**: PI-15 (re-runs), docs

### EA08-16: 97 ignored micro-benchmarks print text and are not tracked

- **Status**: 2
- **Evidence**: 97 `#[ignore]` tests, all measurements or tools (none is a quarantined flake), 36 of them named `bench_*`. For example `crates/physics/src/property_tests.rs:180`, `crates/scene/src/blend_tests.rs:181`, `crates/anim/src/motion_db_tests.rs:444`, `crates/collab/src/perf_tests.rs:36`. No criterion or divan, and no `benches/` folders.
- **Impact**: Measurements cited in the optimization log cannot be compared over time by tools.
- **Recommendation**: Give the micro-benches a `perf-report`-style JSON line (`AXCENITY_BENCH_JSON=1`) and a `bench-check --micro` list of at most 15 named ones with per-machine baselines. Do not migrate to criterion.
- **Acceptance criteria**: `bench-check --micro` runs the list in under 5 min and fails at a regression of 10% or more on any of them.
- **Priority / size**: P3 / M
- **Extends**: PI-2b

### EA08-17: Golden-image coverage is thin and its metric is coarse

- **Status**: 2
- **Evidence**: 6 reference images in the repo (graphics × 4 presets, decals, css). The comparison is an average per channel, with `REFERENCE_TOLERANCE = 6.0` (`crates/player/src/tests.rs:1030,1052`). A missing shadow or light over 5% of the frame can stay under that average. The PI work uses "pictures identical" checks per change, but they are not stored.
- **Recommendation**: Add a second metric: the share of pixels where any channel differs by more than 32 must be 0.5% or less. Add goldens for ray tracing on and off (when the adapter supports it), the UI kit, terrain with grass, and particles. Store references per driver family (lavapipe and radv) where they differ.
- **Acceptance criteria**: Deliberately removing the sun's shadow or one lamp fails the test, shown by a mutation test. At least 12 goldens exist.
- **Priority / size**: P2 / M
- **Extends**: NEW (route to the rendering thread)

### EA08-18: A missing audio device turns every Play into errors

- **Status**: 3
- **Evidence**:
  - `AudioError::Start` ("could not start audio output", `crates/audio/src/lib.rs:76`) reaches the Play output as an error.
  - `every_tutorial_sample_opens_and_plays_in_the_editor` (`crates/editor/src/app/tests.rs:2105`) fails wherever there is no device (`docs/research/qa-audit/report.md:234`, `docs/research/cohesion-pass.md:160`).
- **Impact**: Users on remote desktops, VMs or misconfigured PipeWire setups see red errors. The suite carries a permanent known failure.
- **Recommendation**: Fall back to kira's mock or null backend with a single warning.
- **Acceptance criteria**: With no device, Play shows one Warning and no Errors, and the test passes in the container.
- **Priority / size**: P2 / S
- **Extends**: QA follow-up

### EA08-19: The shipped `dist` profile is never benchmarked

- **Status**: 4
- **Evidence**: The gate builds `--release` (thin LTO) (`docs/benchmarks.md:122`). Releases build `--profile dist` (fat LTO, one codegen unit) (`docs/development.md:85`, `release.yml:225`).
- **Recommendation**: Add a `bench-check --profile dist` option and record one run per release.
- **Acceptance criteria**: Each release has a dist-profile result on the Fedora desktop, and the change against release is noted.
- **Priority / size**: P3 / S
- **Extends**: PI-2

### EA08-20: The doc-test step runs zero doc tests

- **Status**: 7
- **Evidence**: The QA log says "doc tests pass (there are none)" (`docs/research/qa-audit/progress.md:19`). The step is still required in `ci.yml:76`, `check-platform.sh:56`, `CLAUDE.md` and `Testing-Strategy.md`.
- **Recommendation**: Either add a few runnable examples to public APIs (`core`, `perf-report`), or drop the step from the scripts and docs.
- **Acceptance criteria**: The step runs at least 1 doc test, or it is gone.
- **Priority / size**: P3 / S
- **Extends**: NEW

## Outdated docs

| Doc | What it says | What is true |
|---|---|---|
| `wiki/Development/Testing-Strategy.md:20` | "about 3,150" unit tests | 6,357 `#[test]` attributes |
| `wiki/Development/Testing-Strategy.md:60` | The noise list is "in the project memory note" | Nothing in the repo; see EA08-4 |
| `docs/development.md:28` | "The whole suite takes about 25 s with nextest" | About 160 s per run on a 9950X3D (`docs/research/qa-audit/progress.md:24`) |
| `docs/development.md:84` | "the CI and release workflows (off for now)" | Release runs on `v*` tags (`release.yml:12-15`) |
| `docs/research/engine-comparison.md:7,14,162-173,193` | 28 crates and 3,106 tests; XB10k at b3297ca; "not tested on large open worlds" | 53 packages; claim about 480 PRs old; streaming world, PI-13 and Homestead exist |
| `wiki/Performance/Performance-Overview.md:5,39-40` | Verified 2026-11-11; "spatial chunks next"; "Shadow views copy 176-byte instances" listed as open | PI-16 still groups done; PI-10 handed to the frame-thread thread |
| `wiki/Performance/Benchmark-History.md`, `Optimization-Log.md` | Verified 2026-11-11 | PI-0..PI-18 work since 2026-11-28 is not reflected |
| `docs/research/performance-initiative/matrix.md:30` | Regression benchmarks status 1, covering crowd, streaming and showcase | Those runs have no baseline on any machine (EA08-1) |
| `crates/editor/src/play/tests.rs:978` | Points to `docs/development/benchmarks.md` | The file is `docs/benchmarks.md` |
| `wiki/Architecture/Platform-Support.md:16` | Windows "Verified on changes? Yes" | No record of runs; frame pacing on Windows "Not run" (`docs/benchmarks.md:104`) |

## Deliberately not recommended

- **CI on every push or PR, or nightly benches on Actions.** This conflicts with ADR-0018 and the development policy, and M10 is deferred. EA08-4 stays within the release-tag scope.
- **Remote crash upload (Sentry and the like) or telemetry.** Policy rule 1 forbids hosted back ends, and the hosted version is R19/7.5, which is research only. EA08-7 is local files only.
- **Moving the micro-benches to criterion or divan.** A new dependency and harness for no gain over ignored tests plus JSON (EA08-16).
- **A counting allocator.** It is already in the PI matrix (`matrix.md:21`), waiting for Paul's OK on `unsafe`.
- **A coverage gate.** Coverage is measured by hand and reviewed, not enforced (EA08-9), because instrumented builds of `editor`, `render` and `player` would strain a 15 GB machine (QA-019).
- **GPU-driven rendering, Hi-Z, bindless, meshlets.** These belong to the PI-14 decisions, already measured and rejected or deferred.
- **Fuzzing with libFuzzer or cargo-fuzz.** Seeded loops in ordinary tests, as `collab` does, fit "local tests only" better (EA08-10).
- **Lowering the gate's tolerance to 3% for single runs.** The runs vary by up to 6% (`docs/benchmarks.md:131`). An A/B interleaved mode is the right way to see 3% (EA08-2).
