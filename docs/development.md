# Building and testing fast

How to keep builds and test runs short, down to a laptop (the numbers below are from a 6-core Ryzen 5 5500U with 14 GB of RAM).

**Testing is local.** GitHub Actions runs only for releases, and CI only by hand, while the architecture changes ([development policy](development-policy.md#continuous-integration)), so the checks on this page, run on your own machine, are the only verification. Significant engine changes need local tests, and a pull request says what ran and on which OS.

## Tools

Install once:

```bash
cargo install cargo-nextest --locked
cargo install cargo-hakari --locked
```

On Windows, Visual Studio 2022 (17.11 or later) or its Build Tools needs the **Desktop development with C++** workload and the individual component **C++ ATL for latest v143 build tools (x86 & x64)**. wgpu's `static-dxc` feature links Microsoft's DXC shader compiler into the build, and its link needs ATL's `atls.lib` (without it: `LNK1104: cannot open file 'atls.lib'`). Its build script also downloads the compiler with `curl` and `tar`, which Windows 10 and 11 include. GitHub's Windows runners have all of this.

Windows gives a program's main thread the stack its executable asks for, 1 MiB by default, where Linux and macOS give 8 MiB. A debug editor needs more than 1 MiB just to build its state, so the editor's and the player's `build.rs` ask the linker for 8 MiB on Windows (`/STACK` with MSVC, `--stack` with MinGW). A new program that opens the editor or a game on its main thread needs the same; a thread of its own takes `std::thread::Builder::stack_size` instead (`--mcp`). On Linux, `ulimit -s 1024` before running a debug build shows what Windows would do.

## Run the tests with nextest

| Task | Command |
|---|---|
| Every test | `cargo nextest run --workspace` |
| One crate's tests | `cargo nextest run -p axcenity-script` |
| A crate and every crate that uses it | `cargo nextest run --workspace -E 'rdeps(axcenity-core)'` |
| Tests whose name contains a word | `cargo nextest run --workspace jump` |
| Doc tests (nextest skips them): runnable examples in API docs, such as `World::create`, `Version::parse` and `folder_name`; add one where an example explains an API better than words | `cargo test --workspace --doc` |

nextest runs each test in its own process, all crates at once, and keeps going after a failure. `cargo test --workspace` runs the crates one after another and stops at the first crate with a failure, so the crates after it never run. The whole suite takes about 25 s with nextest and 52 s with `cargo test`.

Settings are in `.config/nextest.toml`:

- A test still running after 30 s is marked SLOW. After 2 minutes it's stopped and fails, so a hung test can't stall the run.
- The slowest tests start first. Add a test there when it starts finishing last.
- `--profile ci` (used by the CI workflow, which is off) allows more time.
- A test with a time limit (a frame budget, "within a second") asks `axcenity_core::bench::timing_budget` for it. In a full run it shares the CPUs with hundreds of other tests, so there the limit is ten times looser and only catches a gross slowdown. `cargo nextest run --workspace --profile timing` runs just those tests, one at a time, with their real limits; the platform checks run it as "Time budgets". A new test that calls `timing_budget` goes in that profile's list.
- The tests of `render` and `player` draw on the GPU, so they're in the `gpu` test group: at most 8 run at once. With dozens of processes sharing the GPU, a test's frames waited so long behind the others' that wgpu gave up on them and panicked (`We timed out while waiting on the last successful submission to complete!`).

Line coverage per crate: `python3 scripts/coverage.py` (with `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview`), about once a month. It prints a table for `wiki/Development/Testing-Strategy.md` ("Coverage"), with each crate's floor; a crate under its floor gets a QA ID.

nextest prints a test's output only when it fails, unless you pass `--no-capture`. `cargo test` still works too (add `--no-fail-fast` to run every crate).

Keep single tests short. `axcenity-player`'s `every_example_renders` draws every example on up to four threads sharing one GPU device (15 s one at a time, 5 s now).

## Checking another platform

GitHub Actions runs only for releases. The CI workflow (`.github/workflows/ci.yml`: format, the workspace-hack check, and build, the player having no editor code, clippy and every test on Windows, macOS and Linux) runs only when started by hand (**Actions > CI > Run workflow**), never on pushes or pull requests. The Release workflow runs for release tags ([releases.md](project/releases.md#cutting-a-release)). The priority is stability and development speed over keeping CI infrastructure running, and minutes are spent only on purpose ([development policy](development-policy.md#continuous-integration)). Don't add jobs to `ci.yml`; check any workflow change locally with `python3 scripts/check-workflows.py` first.

Check on the computers themselves instead. Windows and Linux are the primary platforms; macOS is secondary. The scripts also cover what CI never could (the game on a real GPU). From the repository root:

| Platform | Command |
|---|---|
| macOS, Linux | `scripts/check-platform.sh` |
| Windows | `powershell -ExecutionPolicy Bypass -File scripts\check-platform.ps1` |

It runs what CI runs, step for step (format, the workspace-hack check when `cargo-hakari` is installed, otherwise marked SKIP, build, the player having no editor code, clippy, every test, doc tests), then `axcenity-test crates/samples/projects/character` and the dedicated server started with no display (`crates/server/tests/headless.rs`; on Linux, run it from a terminal with no desktop, or over SSH, to be sure). Every step runs even after a failure. The summary is saved to `target/platform-check-<os>.txt`. The crates the player must never link are listed once, in `scripts/player-forbidden-deps.txt`, which both scripts and `ci.yml` read (engineering audit EA08-5).

GPU tests (about 345: render, player, editor) open their device through `axcenity_render::adapters::adapter` and skip, passing, when there's no graphics adapter. The scripts set `AXCENITY_REQUIRE_GPU=1` unless it's already set, which makes such a test fail instead ("no graphics adapter …, and AXCENITY_REQUIRE_GPU=1 says GPU tests must run, not skip"), so a broken driver can't pass the whole render suite unseen (engineering audit EA08-3). The summary says which it was. Mesa's software Vulkan (lavapipe) counts as an adapter; on a machine with neither a GPU nor lavapipe, run with `AXCENITY_REQUIRE_GPU=0`. Set it yourself for `cargo test` the same way.

Packages (installers, `.dmg`, `.deb` and the rest) and File > Build Game for each OS have their own check, `python3 scripts/check-packages.py` ([project/releases.md](project/releases.md#checking-packages)).

A game's whole way, as a developer takes it, has its own check: `scripts/check-game-workflow.sh [template] [seconds]` (macOS, Linux; production readiness P0.4). It makes a project from a template with `axcenity-editor --new-project` (Arena unless given), runs its game tests, builds it with `--build-game` for this computer, serves the built `game.axgame` with `axcenity-server`, and has `axcenity-bots` (3 at 240 fps, clicking every half second) play it for 60 s. It fails if a step fails or the server flags or kicks anyone. Everything goes to `local/game-workflow/<time>/` (logs, the game, the build, the bots' report). `BOTS`, `FPS`, `PORT` and `PROFILE` change it. In the cloud (dev profile) it took 11 minutes after the build, 9 of them Build Game; on 2026-12-22 the Arena passed: 17 of 17 tests, a 254 MB build, 3 bots in, 162 clicks in 30 s, no flags.

Android, iOS and ARM64 Linux have a compile gate, `scripts/check-targets.sh` (Windows: `scripts\check-targets.ps1`): `cargo check` of the player and server for each target whose toolchain is installed ([architecture/portability.md](architecture/portability.md#other-targets)). Run it after changing dependencies, features or OS-specific code.

LAN discovery between two computers is checked by hand: host `crates/samples/projects/part` on one (`cargo run -p axcenity-player -- --host crates/samples/projects/part`), then on another on the same network run `cargo test -p axcenity-net -- --ignored --nocapture a_game_hosted_on_another_computer`. A firewall must let the player take UDP on ports 47800 and 47801.

## The workspace-hack crate

Cargo turns on a dependency's features from the packages a command builds. Without help, `cargo test -p axcenity-script` or `cargo run -p axcenity-player` builds libraries like `serde`, `libc` and `winit` with fewer features than `--workspace` does. Cargo then compiles a second copy of them and of everything built on them. Measured after a full workspace build:

| Command | Without the hack | With it |
|---|---|---|
| `cargo test -p axcenity-script --no-run` | 79 crates, 2 min 20 s | 10 engine crates, 2 s |
| `cargo run -p axcenity-player` | over 5 minutes | 7 engine crates, 5 s |

Each copy was also kept, so the target folder grew to 23 GB instead of 9 GB.

`crates/workspace-hack` (generated by [cargo-hakari](https://docs.rs/cargo-hakari)) fixes this. It depends on those shared libraries with every feature any crate turns on, for Linux, Windows and both Macs, and every engine crate depends on it. So every build gets the same copy.

- **After adding, removing or changing a dependency**, run `cargo hakari generate`, then regenerate `THIRD_PARTY_LICENSES.txt` and `.html` ([project/licensing.md](project/licensing.md)). For a new crate, also run `cargo hakari manage-deps`. To check, run `cargo hakari generate --diff` and `cargo hakari manage-deps --dry-run` (what CI's "Workspace hack" job ran); both print nothing when it's up to date.
- Settings are in `.config/hakari.toml`. `http` and `httparse` are left out (`final-excludes`) so the player doesn't depend on the editor's HTTP crates, and `winit` so the dedicated server builds no window crates (roadmap M8; check with `cargo tree -p axcenity-server -e normal -i winit`).
- The player still gets the union of features (for example `winit`'s default features, which the editor alone wouldn't turn on). Release builds already did this, since they build the editor and player in one command.

## Patched dependencies

`vendor/` holds copies of crates.io releases with small fixes of ours, used through `[patch.crates-io]` in the workspace `Cargo.toml` and left out of the workspace. `vendor/README.md` lists each change and how to carry it over when upgrading. Today that's rapier3d.

## Build settings

- **Optimized libraries, line tables only.** `[profile.dev.package."*"]` in the workspace `Cargo.toml` optimizes third-party crates (and the engine crates under Debug builds) in debug builds. It keeps only file-and-line debug info for third-party crates, so panics and backtraces still name the line. The engine's own crates keep full debug info for a debugger. With full debug info everywhere, the editor binary was 1 GB instead of 550 MB, a cold build peaked at 3.9 GB of RAM instead of 2.4 GB, and edits rebuilt 15–30% slower.
- **Debug builds.** `cargo run -p axcenity-editor` is a debug build: quick to rebuild after an edit, slow to draw. Besides third-party crates, the engine crates that run every frame are optimized in it too (`render`, `scene`, `physics`, `terrain`, `assets`, `anim`, `core`, `render-types`, `ui`, `locale`, `script`, `gameplay`, `character`, `audio`, `sim`, `editor-kit`, `editor-tools` and the heavy-work ones), at no cost to rebuilds: an edit to `ui` rebuilt the editor in 28 s at opt-level 3 against 31 s before, one to `core` 35 s against 36 (4-core cloud machine, 2026-12-29). The `editor` crate itself stays unoptimized: at opt-level 1 a one-line edit rebuilt in 76 s instead of 25. So a debug editor still draws slower than a release one, and its Scene view bar shows **Debug build** beside the frame rate, with how to start the fast one (`cargo run --release -p axcenity-editor`). Read frame rates, and compare the engine with others, only in a release build (the owner read a debug editor's 40 fps as the engine's, 2026-12-29). wgpu turns on its debugging in a debug build (`InstanceFlags::DEBUG`), which also writes each shader's WGSL lines into its SPIR-V for a shader debugger; naga finds each statement's line by counting from the top of the source, so that made every pipeline build slow, and opening a forest project took 89 s instead of 70 in the cloud (lavapipe, 2026-12-30). The patched wgpu-hal leaves the lines out (Vulkan) unless `AXCENITY_SHADER_DEBUG_INFO=1` asks for them, as for stepping through a shader in RenderDoc ([vendor/README.md](../vendor/README.md)).
- **Pinned toolchain.** `rust-toolchain.toml` names one Rust release (1.97.0), and the CI and release workflows (off for now) install the same one (`dtolnay/rust-toolchain@1.97.0`). Clippy runs with `-D warnings`, so on `stable` a new compiler's new lints could fail the checks with no code change. Raise all three together, and fix the new warnings in the same change.
- **Release and dist profiles.** `--release` uses thin LTO and keeps line tables, so panics still name the line. `release.yml` builds with `--profile dist` (into `target/dist/`): fat LTO, one codegen unit and stripped debug info, for the fastest shipped binaries at the cost of a longer build. Every profile keeps `panic = "unwind"`: asset loaders and editor Play recover from panics with `catch_unwind`.
- **Linker.** Rust links with LLD on x86-64 Linux by default, which is already fast. A faster linker such as mold saves little here.
- **rust-analyzer** gets its own target folder (`rust-analyzer.cargo.targetDir` in `.vscode/settings.json`). Its checks on save then don't hold the build lock, which would otherwise keep `cargo` waiting with "Blocking waiting for file lock". Its first check builds once into `target/rust-analyzer`.

Rebuild times after an edit: about 9 s to rebuild every test after a change to `core`'s API, 5–6 s for the editor binary or its tests after an editor change, and 2 s for one crate's tests.

## Low memory

If the machine starts swapping during a build, use fewer parallel jobs: `cargo build -j 4`, or `CARGO_BUILD_JOBS=4` in your shell. The biggest single compiler or linker process in a cold build peaks around 2.4 GB.

The target folder only grows (each `Cargo.lock` change keeps old builds). `cargo clean` empties it, and the next build is a cold one: about 6 minutes for every test on the laptop above.

## Changelog entries and translation changes

Pull requests must not edit the same lines, or every merge after the first conflicts. The shared history pages and the translation catalogs were where they all met, so each change now adds a file of its own instead:

| A change that… | Adds | Never edits (in a feature pull request) |
|---|---|---|
| belongs in the Engineering changelog, or edits wiki pages | `wiki/Changelog/Entries/<YYYY-MM-DD>-<slug>.md` ([format](../wiki/Changelog/Entries/README.md)) | `wiki/Changelog/Engineering-Changelog.md`, `Documentation-History.md`, Home's "Recently updated" |
| users will notice | `releases/unreleased/<slug>.toml` (as before) | |
| adds or changes interface text | `assets/locales/changes/<slug>.json`, `{code: {english: text}}` for every language, made by `python scripts/i18n/strings.py add <slug>.json` ([translations](editor/translations.md#adding-or-changing-text)) | `assets/locales/<code>.json` |

`python scripts/check-wiki.py` checks the entries and `python scripts/i18n/strings.py check` the translation changes (both read them as part of their pages and catalogs). From time to time one pull request of its own runs `python scripts/changelog.py fold` and `python scripts/i18n/strings.py fold`, which move them into the pages and catalogs and delete them (the organize skill does this). Day pages and catalogs written before 2026-12-23 stay as they are; pull requests opened before then that edit them merge as before.
