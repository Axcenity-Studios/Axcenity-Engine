# Benchmark requests

GPU timings come only from the owner's desktop (Ryzen 9 9950X3D, Radeon RX 9070 XT, Fedora; see [baselines.md](baselines.md)), and that machine runs one pinned benchmark at a time. The realism thread ("Match Unity performance and realistic lighting") runs them all, so the performance initiative asks for a run with a request in the form below. Each request goes to that thread as one message; it folds it into its next paste for the owner and answers with the output.

Until a request's output comes back, every number it would give is **pending**: the roadmap and pull requests say "pending on R*n*", never an estimate.

## The form

```markdown
### R<n>: <what it measures, one line>

- **Asked by**: <thread>, <date>; **for**: <PI item or PR>
- **Commit or branch**: <origin/main at <sha>, or a pushed branch at <sha>>; before-and-after runs give both
- **Build**: <exact commands, e.g. `cargo build --release -p axcenity-player -p axcenity-editor`>
- **Command**: <the exact command line, from the repository root>
- **Scene and camera**: <project, its copy (cooked or not), view or sequence>
- **Resolution**: <width × height as the window really is, and how it's made (window, borderless, offscreen)>
- **Graphics settings**: <the settings file, e.g. `benchmarks/features/owner-ultra.json`, and any change>
- **Warm-up**: <frames or seconds before measuring>
- **Runs**: <how many; which is shown (median run) and the range>
- **Metrics**: <e.g. average fps, 1% and 0.1% lows, median and p99 frame ms, GPU frame and passes, VRAM, CPU cores, bound>
- **Output**: <the files to return, e.g. the run folder's `summary.json`, `collect.py` table, or an Axcenity report's `.json` and `.md`>
- **Conditions**: pinned to `taskset -c 0-7,16-23`, vsync off, window visible and in front, nothing else running, native resolution (no upscaling, no frame generation) unless the request says otherwise
```

Results from a dynamic or upscaled resolution, or with frame generation, are always reported apart from native ones, with the setting named.

## Open requests

### R1: Desert Homestead at 1280 × 720, three engines

- **Asked by**: performance initiative, 2026-11-29; **for**: [baselines.md](baselines.md) "Still to measure"
- **Commit or branch**: origin/main at the time of the run (record its sha)
- **Build**: `cargo build --release -p axcenity-player -p axcenity-editor`
- **Command**: `python3 benchmarks/cross-engine/homestead/run.py --engine all --size 1280x720 --label three-720`, then `python3 benchmarks/cross-engine/homestead/collect.py three-720-1280x720` (run.py names the folder `<label>-<size>`)
- **Scene and camera**: the six still views and the 61-second tour, cooked copies, as in `benchmarks/cross-engine/homestead/README.md`
- **Resolution**: 1280 × 720 windows; record each engine's real window size
- **Graphics settings**: `benchmarks/features/owner-ultra.json`; Unity and Unreal ports as in the 2026-11-28 runs
- **Warm-up**: `run.py`'s own (60 frames Axcenity, 240 Unity)
- **Runs**: 3 each, median run shown with the range
- **Metrics**: fps, 1% low, VRAM, memory, CPU cores, Axcenity's frame thread ms, driver and engine versions
- **Output**: the `collect.py` table and the runs' summary files

### R2: Desert Homestead at 3840 × 2160, three engines

As R1 with `--size 3840x2160 --label three-2160`. The desktop's screen is 2560 × 1440, so this needs either a 4K display or an offscreen size in each engine: the realism thread says which it can do before running, and the result names the method.

### R3: Desert Homestead at a true matched 2560 × 1440

The 2026-11-28 runs had Axcenity and Unity at 2560 × 1405 (GNOME's window) and Unreal at 2560 × 1440. Run all three at one size: 2560 × 1440 borderless or fullscreen if each engine can, otherwise all three at 2560 × 1405 (`--size 2560x1405`). Otherwise as R1, label `three-1440-matched`.

### R4: startup with and without the disk pipeline cache, native Vulkan

- **Asked by**: performance initiative (PI-3), 2026-11-29; **for**: [README.md](README.md) PI-3 and [matrix.md](matrix.md)
- **Why**: lavapipe stores nothing in an app's pipeline cache, so the container can't say whether the cache helps. Only Vulkan has one (Linux; Windows uses DirectX 12 and keeps the driver's cache), so this is the Fedora checkout.
- **Commit or branch**: origin/main after the PI-3 PR (record its sha)
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: four runs, each `target/release/axcenity-player --bench 120 --bench-report <folder> <project>`, logging at info (`RUST_LOG=info`):
  1. `AXCENITY_PIPELINE_CACHE=off` (no cache, the driver's own only)
  2. `AXCENITY_PIPELINE_CACHE=/tmp/axc-pc` with the folder deleted first (empty cache)
  3. the same again (loaded cache)
  4. the same with the driver's cache off too (`MESA_SHADER_CACHE_DISABLE=true` on RADV, `__GL_SHADER_DISK_CACHE=0` on NVIDIA): loaded cache, no driver cache
- **Scene and camera**: Desert Homestead (cooked) and S10k; default camera
- **Resolution**: 2560 × 1440
- **Graphics settings**: `benchmarks/features/owner-ultra.json`
- **Warm-up**: none beyond `--bench`'s: the startup is what's measured
- **Runs**: each of the four twice
- **Metrics**: the log's "graphics pipelines ready in … ms" and "pipeline cache …" lines; the report's startup notes (first frame, launch to first frame) and worst warm-up frame; the cache file's size
- **Output**: the log lines and the four reports' Markdown


### R5: dynamic resolution holding a target on the desktop GPU

- **Asked by**: performance initiative (PI-4), 2026-11-29; **for**: [README.md](README.md) PI-4 and [../../rendering/settings.md](../../rendering/settings.md) "Dynamic resolution"
- **Why**: lavapipe is always far over any target, so the container shows only that the scale comes down; whether it settles, holds the target and keeps the picture steady needs a real GPU.
- **Commit or branch**: origin/main after the PI-4 PR (record its sha)
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: `target/release/axcenity-player --bench 1800 --bench-report <folder> --size 3840x2160 --graphics <file> <project>`, three settings files: `benchmarks/features/owner-ultra.json` as is (native), the same with `"render_scale": 0.75` (fixed), and the same with `"dynamic_resolution": {"target_fps": 90, "min_scale": 0.5, "max_scale": 1.0}` (dynamic); then `axcenity-bench-check --compare` of native against dynamic
- **Scene and camera**: Desert Homestead (cooked), its tour (`AXCENITY_BENCH_TIMELINE` on for the dynamic run)
- **Resolution**: 3840 × 2160
- **Graphics settings**: as above
- **Warm-up**: `--bench`'s own
- **Runs**: 2 each
- **Metrics**: average and 1% low frame rate, GPU frame median and p95, the report's average render scale and `scaling`, how often the scale changed (the timeline), and a look at the picture while it changes (any visible pumping)
- **Output**: the three reports' Markdown, the comparison, and a sentence on how it looked

### R6: the stress scenes' GPU side on the desktop

- **Asked by**: performance initiative (PI-8), 2026-11-29; **for**: [baselines.md](baselines.md#pi-8-stress-scenes) and the matrix's Phase 18 rows
- **Why**: lavapipe draws on the CPU, so the container's GPU times for lights, particles, characters and parts say nothing about a real GPU. The CPU side is measured already.
- **Commit or branch**: origin/main after the PI-8 PR (record its sha)
- **Build**: `cargo build --release -p axcenity-testing -p axcenity-player`
- **Command**: for each workload `parts lights bodies particles characters` and level `low mainstream high`: `target/release/axcenity-test --make-stress target/stress-<w>-<l> --workload <w> --level <l>`, then `target/release/axcenity-player --bench 600 --bench-report target/stress-reports/<w>-<l> --size 2560x1440 --graphics benchmarks/features/owner-ultra.json target/stress-<w>-<l>`
- **Scene and camera**: where Play starts (the scenes place no camera of their own), the same as in the container's runs
- **Resolution**: 2560 × 1440 window (record the real size)
- **Graphics settings**: `benchmarks/features/owner-ultra.json`
- **Warm-up**: `--bench`'s own
- **Runs**: 1 each (15 runs, about 15 minutes with the scene writes); a second run only of any scene under 30 fps
- **Metrics**: average and 1% low frame rate, GPU frame median and its passes, frame thread median, draw calls, video memory, bound
- **Output**: the fifteen reports' Markdown (or one table of the metrics above)

### R7: the revision log's cost with thousands of falling bodies

- **Asked by**: performance initiative (PI-17), 2026-11-29; **for**: [baselines.md](baselines.md#pi-17-the-worlds-revision-log-and-the-query-ball-tree) and the PI-17 PR (it shouldn't merge before this)
- **Why**: callgrind counts +0.4 to +0.6% instructions for falling bodies, but the container's wall clock varied ±5% between sessions (bodies high +5.3% in one, −0.2% in another). The 3% median threshold needs a quiet machine.
- **Commit or branch**: `perf/change-journal` against `perf/stress-scenes` (its base; record both shas)
- **Build**: `cargo build --release -p axcenity-testing` on each, copied to two names
- **Command**: `axcenity-test --make-stress target/stress-bodies-<l> --workload bodies --level <l>` for `low mainstream high` (and `--workload parts --level high`), then each build `axcenity-test target/stress-bodies-<l> --bench 600`, alternating builds, the order swapped each round
- **Scene and camera**: the stress scenes (no drawing)
- **Resolution**: none (test runner)
- **Graphics settings**: none
- **Warm-up**: `--bench`'s own
- **Runs**: 4 rounds a scene, pinned to one core set, nothing else running
- **Metrics**: frame, Physics and Characters medians, p99, 1% low
- **Output**: the runs' summary lines, or one table of medians of the four rounds

### R8: the frame's thread at 1280 × 720 before and after the 720p cuts

- **Asked by**: thread "Cut frame thread cost at 720p", 2026-11-29; **for**: the 720p frame-thread PR and [../../rendering/performance.md](../../rendering/performance.md#the-frames-thread-at-1280--720-desert-homestead-2026-11-29)
- **Why**: the container's noop bench gives the frame's thread 21.3 → 18.2 ms (−15%) with identical counts, but the container is 5 to 9 times slower than the desktop and varies about 5% between runs; R1 says the desktop's frame's thread (3.8 to 4.7 ms) is what holds 720p back
- **Commit or branch**: `perf/frame-thread-720p` against origin/main at its base (record both shas)
- **Build**: `cargo build --release -p axcenity-player` in two worktrees (one per sha)
- **Command**: in each worktree, `python3 benchmarks/cross-engine/homestead/run.py --engine axcenity --what stills --size 1280x720 --label ft-<base|new>`, alternating worktrees, the order swapped each round; then `collect.py` on each folder
- **Scene and camera**: the six still views, cooked copy, as R1
- **Resolution**: 1280 × 720 window, as R1
- **Graphics settings**: `benchmarks/features/owner-ultra.json`
- **Warm-up**: `run.py`'s own
- **Runs**: 3 a build (`run.py`'s default), median shown with the range
- **Metrics**: fps, 1% low, `cpu_frame_thread_ms`, `cpu_render_step_ms` and every `cpu_sections_ms` entry, the Draw list stage, GPU frame ms
- **Output**: one table per view of base against new (the same columns as `r1-720p-sections.md`), and whether the frame is still CPU-bound

### R9: the ray traced scene's build, step by step

- **Asked by**: performance initiative (PI-18), 2026-11-29; **for**: [README.md](README.md) PI-18 and [../../rendering/ray-tracing.md](../../rendering/ray-tracing.md) "Timing"
- **Why**: RP2's runs put 0.45 to 1.92 ms of GI On's cost in the Acceleration structures pass. It is one pass on the GPU, so which step (sway bending, new meshes' BLASes, posed and bent copies, still groups, the TLAS) costs needs the step split, and only a real GPU times it.
- **Commit or branch**: `perf/ray-scene-steps` (record its sha)
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: the realism pass's RP2 GI On runs (their commands in `target/rp2/tables.md` of the perf worktree), each twice with `AXCENITY_RAY_STEP_TIMES=1` and twice without, alternating; GI Off once for reference
- **Scene and camera**: Overgrown Street at the spawn, Desert Homestead's tour (cooked), hero, as RP2
- **Resolution**: 2560 × 1373 window, as RP2
- **Graphics settings**: `benchmarks/features/owner-ultra.json` with ray traced GI on, as RP2
- **Warm-up**: `--bench`'s own
- **Runs**: 2 a setting
- **Metrics**: the Acceleration structures pass's mean with and without the switch, each `Acceleration structures: <step>` part with the switch, and the counts `traced bent`, `traced posed`, `traced moving triangles`, `traced groups`, `ray groups built`, `ray meshes built`, `TLAS rebuilt`, `traced instances`
- **Output**: one table per scene of the steps and counts

### R10: still groups chosen by their own square, on the tour

- **Asked by**: performance initiative (PI-18), 2026-11-30; **for**: [README.md](README.md) PI-18 and the stable ray groups PR
- **Why**: R9 put 1.55 ms of the tour's acceleration structures in still groups built again as the camera flies (12 a frame). Groups are now chosen by their square's own distance; the container shows 404 → 14 groups built again over a 40-frame flight, but only the desktop times it, and bigger squares may cost the rays a little.
- **Commit or branch**: `perf/stable-ray-groups` (record its sha); the same build with `AXCENITY_RAY_GROUPS_BY_ITEM=1` is the before
- **Build**: `cargo build --release -p axcenity-player -p axcenity-editor`
- **Command**: R9's GI On runs (`axc-rt-steps/target/r9/`), each scene four times alternating with and without `AXCENITY_RAY_GROUPS_BY_ITEM=1`, all with `AXCENITY_RAY_STEP_TIMES=1` for the step split, then twice more each way without it for totals
- **Scene and camera**: as R9: Overgrown Street at the spawn, Desert Homestead's tour, hero
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json`
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the Acceleration structures pass and its steps, `ray groups built`, `traced groups`, `traced instances`, and the passes that trace rays (Ray traced shadows, GI, AO, reflections) each way; GPU frame, fps and 1% low
- **Output**: one table per scene, before against after

### R11: still parts in shared groups on the desktop

- **Asked by**: thread "Cut frame thread cost at 720p", 2026-11-30; **for**: the PI-16 PR (still parts in shared groups) and [../../rendering/performance.md](../../rendering/performance.md#still-parts-in-shared-groups-pi-16)
- **Why**: R6 had `parts high` (100,000 still parts) at 33 fps with the frame's thread at 27.1 ms against a 5.3 ms GPU frame. The container's noop bench gives `build_draw_list` 47.3 → 1.3 ms and the renderer 40.7 → 26 to 29 ms with identical counts, but only the desktop says what the frame rate becomes, and Desert Homestead should not get slower
- **Commit or branch**: `perf/still-groups` against origin/main at its base (record both shas)
- **Build**: `cargo build --release -p axcenity-player -p axcenity-testing` in two worktrees (one per sha)
- **Command**: (1) for `--level mainstream` and `--level high`: `target/release/axcenity-test --make-stress target/stress-parts-<l> --workload parts --level <l>` once, then `target/release/axcenity-player --bench 600 --bench-report target/r11/<build>-parts-<l> --size 2560x1440 --graphics benchmarks/features/owner-ultra.json target/stress-parts-<l>` with each build, plus the new build with `AXCENITY_GROUP_STILL_PARTS=off` as a third, alternating, the order swapped each round; (2) Desert Homestead stills as R8: `python3 benchmarks/cross-engine/homestead/run.py --engine axcenity --what stills --size 1280x720 --label sg-<base|new>` in each worktree, alternating, then `collect.py`
- **Scene and camera**: (1) where Play starts, as R6; (2) the six still views, cooked copy, as R1
- **Resolution**: (1) 2560 × 1440 window, (2) 1280 × 720 window (record the real sizes)
- **Graphics settings**: `benchmarks/features/owner-ultra.json`
- **Warm-up**: `--bench`'s and `run.py`'s own
- **Runs**: (1) 2 rounds a scene and build, (2) 3 a build (`run.py`'s default); medians shown with the range
- **Metrics**: (1) average and 1% low fps, frame thread median, the Draw list stage and every CPU section, GPU frame median, draw calls, bound; (2) as R8
- **Output**: one table per scene of base, new and new-with-grouping-off, and one per Homestead view of base against new

### R12: half the bent plants' bundles built each frame, in Overgrown Street

- **Asked by**: performance initiative (PI-18), 2026-11-30; **for**: [README.md](README.md) PI-18 and the half-rate bent bundles PR
- **Why**: R9 put 1.33 ms of Overgrown Street's 1.69 ms Acceleration structures pass in the posed and bent copies' BLASes, built every frame. The owner chose (2026-11-30) to build each bent bundle every other frame, half of them each frame; the container shows half the bundles built a frame and the same picture on a still clock, but only the desktop times it.
- **Commit or branch**: `perf/half-rate-bent` (record its sha); the same build with `AXCENITY_BEND_EVERY_FRAME=1` is the before
- **Build**: `cargo build --release -p axcenity-player -p axcenity-editor`
- **Command**: R9's GI On runs (`axc-rt-steps/target/r9/`), each scene four times alternating with and without `AXCENITY_BEND_EVERY_FRAME=1`, all with `AXCENITY_RAY_STEP_TIMES=1` for the step split, then twice more each way without it for totals
- **Scene and camera**: Overgrown Street at the spawn (the windy one), and the hero as a check that a lighter scene doesn't get slower
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json`
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the Acceleration structures pass and its steps, `traced bundles`, `bundles built`, `traced bent`, `traced moving triangles`, and the passes that trace rays (Ray traced shadows, GI, AO, reflections) each way; GPU frame, fps and 1% low, and the frame thread's Ray scene section
- **Output**: one table per scene, before against after, and a look at the leaves' shadows in motion (any visible trail)

### R13: the frame thread's Ray traced scene section, step by step, in Overgrown Street

- **Asked by**: performance initiative (PI-18), 2026-11-30; **for**: [README.md](README.md) PI-18 and the next cut
- **Why**: R12 showed Overgrown Street bound by the frame's thread: its Ray traced scene section alone is 9.2 ms (fps unchanged though the GPU saved 0.6 ms). The section is now timed step by step (`RayCpuStep`, `AXCENITY_RAY_STEP_TIMES`), and only the desktop has the scene.
- **Commit or branch**: `perf/ray-cpu-steps` (record its sha)
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: R9's GI On run for Overgrown Street at the spawn with `AXCENITY_RAY_STEP_TIMES=1`, twice; once more with ray traced shadows Medium added (the owner's play settings trace shadows too)
- **Scene and camera**: Overgrown Street at the spawn
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json`, and the same with `ray_traced_shadows: Medium`
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the table "Within the frame's thread's sections, by step" (median and p95 of each step), the "Drawing on the frame's thread, by section" table, `traced instances`, `traced groups`, `traced bundles`, fps and 1% low
- **Output**: the two tables per run

### R14: the Ray traced scene section's per-item work cut, in Overgrown Street

- **Asked by**: performance initiative (PI-18), 2026-11-30; **for**: [README.md](README.md) PI-18
- **Why**: R13 found the 9.4 ms section to be per-item work spread over every step. The change after #511 cuts it (cloud: 7.43 → 6.73 ms on `bench_ray_scene_preparation`); only the desktop says what Overgrown Street gains, and whether fps moves.
- **Commit or branch**: before `e2e379d` (#511), after `perf/ray-scene-items` (record both shas)
- **Build**: `cargo build --release -p axcenity-player`, once for each
- **Command**: R13's GI On run for Overgrown Street at the spawn with `AXCENITY_RAY_STEP_TIMES=1`, before and after alternated, three times each
- **Scene and camera**: Overgrown Street at the spawn
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json`
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the table "Within the frame's thread's sections, by step" (median and p95 of each step), the Ray traced scene section and the frame thread's total, `traced instances` and (after only) `TLAS instances`, fps and 1% low, GPU frame
- **Output**: a before/after table of the medians; pass when the section drops and no other section or the 1% low gets worse by more than the thresholds (3% median, 5% 1% low)

### R16: motion history beside the ray traced scene (PI-18)

- **Asked by**: performance initiative (PI-18), 2026-11-30; **for**: [README.md](README.md) PI-18
- **Why**: R15 showed Overgrown Street's frame thread (27.5 to 28.0 ms) only just over its GPU frame (26 ms). Motion history (1.9 ms there) now runs on a renderer thread while the frame's thread prepares the ray traced scene (`parallel::beside`); `AXCENITY_MOTION_BESIDE_RAYS=0` runs them one after the other, as before.
- **Commit or branch**: `perf/ray-still-cache` (record its sha); one build serves both
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: R13's run for Overgrown Street at the spawn and R10's Homestead tour, `gi-high-hw.json`, with `AXCENITY_MOTION_BESIDE_RAYS=0` and unset, alternated, three runs each, without `AXCENITY_RAY_STEP_TIMES`
- **Scene and camera**: Overgrown Street at the spawn; Desert Homestead's tour
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json` (TAA on, so motion history runs)
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the frame thread's total and its sections (Motion history and Ray traced scene above all), GPU frame, fps, 1% low, bound
- **Output**: a before/after table per scene; pass when the frame thread drops and fps or 1% low get no worse than the thresholds (3% median, 5% 1% low)

### R17: still groups taken whole (PI-18)

- **Asked by**: performance initiative (PI-18), 2026-12-01; **for**: [README.md](README.md) PI-18
- **Why**: Paul chose to build the still-group cache (2026-11-30). A still group nothing about has changed is taken from the last frame whole and none of its items is worked out again; on the cloud's field bench the Ray traced scene section went from 7.35 to 2.46 ms with the camera standing, and within 1% walking. Only the desktop has Overgrown Street (113,893 traced items, section 9.0 to 9.4 ms in R13) and the tour.
- **Commit or branch**: `perf/ray-group-cache` (record its sha); one build serves both, `AXCENITY_NO_RAY_GROUP_CACHE=1` turned the cache off (now off by default; `AXCENITY_RAY_GROUP_CACHE=1` turns it on)
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: R13's run for Overgrown Street at the spawn (camera standing) and R10's Homestead tour (camera moving), `gi-high-hw.json`, with `AXCENITY_NO_RAY_GROUP_CACHE=1` and unset, alternated, three runs each; once more each way for Overgrown with `AXCENITY_RAY_STEP_TIMES=1`
- **Scene and camera**: Overgrown Street at the spawn; Desert Homestead's tour
- **Resolution**: 2560 × 1373 in a headless mutter, as R9
- **Graphics settings**: RP2's `gi-high-hw.json`
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: the frame thread's total and its Ray traced scene section (and its steps in the step-timed run), `ray groups taken whole`, `traced groups`, GPU frame, fps, 1% low, bound
- **Output**: a before/after table per scene; pass when the section drops in Overgrown and the tour's frame thread, fps and 1% low get no worse than the thresholds (3% median, 5% 1% low)
- **Result** (2026-12-06, this thread on the PC, main f8b81ab41, `Axcenity-Engine-r17/r17-logs/table.md`): failed in Overgrown. Overgrown spawn: the section 2.48 → 2.84 ms (+14.3%), 112 of 117 groups taken whole, frame thread 13.20 → 13.23 ms, fps 59.44 → 59.47, 1% low 44.06 → 44.60 (GPU-bound). Step-timed pair: `wanted items` 0.97 → 1.84 ms, `still groups` 0.35 → 0.12, `layout` 0.24 → 0.12, mesh BLASes 0.16 → 0.09, tables 0.33 → 0.28. Tour: the section 1.82 → 1.84 ms, fps 108.5 → 108.6, frame thread 7.06 → 7.10 ms, 1% low 66.54 → 66.12, no group taken. Overgrown now traces about 22,000 instances (since #786), not R13's 114,000, so the parallel work saved is smaller than the serial per-draw checks. The cache is now off unless `AXCENITY_RAY_GROUP_CACHE=1`.

### R18: new textures read away from the frame (RV1)

- **Asked by**: performance initiative (RV1, from the RT-vs-Unreal benchmark thread's step logs), 2026-12-01; **for**: [README.md](README.md) PI-18
- **Why**: the "tables" step of the ray traced scene held tour frames 388, 458 and 659 up by up to 112 ms (median 0.135 ms), halving the tour's RT 1% low, and rt-all's first frame took 4,768 ms against 715. Both come from reading a texture met for the first time on the frame's thread: decoding a cooked texture's file (`Image::rgba`), then shrinking its alpha (`shrunk_alpha`) or averaging its color (`average_color`). The branch does both on a thread of their own for a shown renderer and traces the item solid (or mid grey to GI) until they're in.
- **Commit or branch**: `perf/ray-alpha-async` (record its sha) against main at its merge base
- **Build**: `cargo build --release -p axcenity-player`
- **Command**: the benchmark thread's tour run with `rt-shadows-ao` and the `rt-all` first-frame run, each on main and the branch, alternated, three runs each; once more each way with `AXCENITY_RAY_STEP_TIMES=1`
- **Scene and camera**: Desert Homestead's tour
- **Resolution**: 2560 × 1440, as `runs/p4-steps-*-2560x1440/`
- **Graphics settings**: the benchmark thread's `rt-shadows-ao` and `rt-all` configs
- **Warm-up**: `--bench`'s own
- **Runs**: as above
- **Metrics**: 1% low, fps, frame thread median, the "tables" step's max and median, first frame (ms), and how long until holes show on the first leaves met (by eye, or `textures_waiting` back to 0)
- **Output**: a before/after table; pass when the tables step's max drops below 5 ms, the 1% low recovers, the first frame drops, and median frame time gets no worse than 3%
- **Result** (2026-12-01, the benchmark thread, runs on the PC in `target/cross-engine/homestead/runs/r18*`): passed. rt-shadows-ao: fps 95.7 → 93.8, 1% low 50.4 → 63.7, frame thread median 6.00 → 5.98 ms, Ray traced scene max 102 → 8 ms, tables max 101.15 → 1.94 ms, first frame 738 → 656 ms; rt-all: first frame 4,812 → 682 ms, 1% low 63.0 → 63.1. The −2% median was GPU (ray traced shadows 1.62 → 1.78 ms, AO 1.64 → 1.74). R18b (one build, `AXCENITY_RAY_TEXTURES_IN_FRAME`) and R18c (with the new counts: 12 alpha layers, 630 slots with holes, 0 waiting in both) kept it; R18d: with `AXCENITY_RAY_ALPHA_LAYERS=16` async 97.0 fps (shadows 1.617, AO 1.631 ms, 1% low 64.4), in-frame 96.3 (1.620, 1.640, 50.2), async grown from 4 94.4 (1.778, 1.737). The array grown during the run samples slower; it now starts 32 deep. `--bench` steps its clock by frames (1/60 s), so frame N is the same tour moment in every run. R18e (#676's head, nothing set): 95.2 fps, 1% low 61.8, ray traced shadows 1.62 ms median, AO 1.63, 12 alpha layers, 630 slots with holes, 0 waiting; Overgrown Street's spawn uses 3 layers.
