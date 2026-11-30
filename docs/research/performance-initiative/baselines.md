# Performance initiative: baselines

What the initiative's work is compared against. Originals are never edited: each source below stays as it was, and new runs go beside them with their date, commit, machine and command.

## Desert Homestead, three engines (the cross-engine regression baseline)

Source: [`benchmarks/cross-engine/homestead/results.md`](../../../benchmarks/cross-engine/homestead/results.md), section "Unreal Engine 5 beside the two (2026-11-28)". Scene, materials, cameras and settings: that folder's README; the Unreal port was merged as PR #461 from branch `bench/homestead-unreal`. **Verified 2026-11-28**: the figures in Paul's brief (section 22) match that section exactly.

- Machine: Ryzen 9 9950X3D, Radeon RX 9070 XT 16 GB, Fedora 45, kernel 7.3.4, Mesa 26.2.7 (RADV), GNOME on Wayland. Pinned to CPUs 0-7 and 16-23, vsync off, three runs each, median run shown, every run GPU-bound (98 to 100% load).
- Axcenity: origin/main `4ecf2a40`, release `axcenity-player`, `benchmarks/features/owner-ultra.json` (Ultra; shadows Ultra to 300 studs; TAA; contact shadows; no ray tracing; no real-time GI), cooked copies (`axcenity-editor --cook`). Vulkan. Native resolution, no upscaling, no frame generation.
- Unity 6000.6.10f1, HDRP 17.6.0, Vulkan, Mono player, GPU Resident Drawer with GPU occlusion culling. Unreal 5.9.0 preview (CL 60738873), Vulkan, Shipping, the engine's LOD and cull rules imposed, no Nanite, Lumen, virtual shadow maps or TSR.

Frames a second (1% low in brackets):

| View | Axcenity 1920×1080 | Unity 1920×1080 | Unreal 1920×1080 | Axcenity 2560×1405 | Unity 2560×1405 | Unreal 2560×1440 |
|---|---:|---:|---:|---:|---:|---:|
| Hero | 185.6 (144) | 235.1 (226) | 182.7 (162) | 143.6 (120) | 164.7 (159) | 169.0 (150) |
| Mailbox | 185.1 (146) | 232.7 (223) | 191.3 (148) | 144.2 (129) | 163.5 (158) | 182.8 (161) |
| Porch | 228.4 (157) | 238.7 (217) | 195.1 (172) | 192.0 (136) | 167.5 (162) | 183.3 (163) |
| Truck | 209.0 (149) | 227.0 (185) | 170.9 (152) | 175.0 (132) | 160.7 (155) | 164.2 (146) |
| Windmill | 240.6 (162) | 257.9 (229) | 169.8 (152) | 205.3 (142) | 180.0 (162) | 161.4 (144) |
| Crane | 192.1 (137) | 250.6 (232) | 182.0 (161) | 148.7 (121) | 173.4 (159) | 170.2 (149) |
| 61-second tour | 203.3 (140) | 219.6 (31) | 184.2 (151) | 162.9 (123) | 156.8 (31) | 173.6 (145) |

Video memory at 1920 × 1080: Axcenity 2.9 GB, Unity 3.8 GB, Unreal 2.3 GB. Memory: 2.7 to 2.9 GB, 1.5 GB, 1.1 GB. CPU time used: 2.2 to 2.9, 4.9 to 6.8, 1.2 to 1.5 cores. Axcenity's frame thread: 3.75 to 4.53 ms.

Notes on comparing:

- 2560 × 1405 is what GNOME gives a window asked to be 2560 × 1440; Unreal's came out 2560 × 1440 (2.5% more pixels).
- Unity's tour 1% low (31) is its own LODGroup resets at the five cuts, not drawing.
- Unity's plants don't sway, and its shadows follow cut-outs; the Unity port ends plant shadows at 35% of their distance.

**Still to measure** (brief section 22): 1280 × 720 and 3840 × 2160 in all three engines (the desktop's screen is 2560 × 1440, so 3840 × 2160 needs an offscreen size or another display), and the driver and engine version list per run in one table. These are pinned GPU runs on the owner's desktop: they go through the realism thread's paste, one run at a time.

## Engine benchmarks (per machine)

- `benchmarks/baselines.json`: `axcenity-bench-check` baselines per machine (s10k, crowd, streaming, showcase views, s10k with 8 server players). Run with `cargo run --release -p axcenity-testing --bin axcenity-bench-check -- --machine <name>`.
- `docs/benchmarks.md`: S10k on every host, physics, scripts, navmesh, replication to 8 players, streaming world, UI layout, cooked textures and models; dated tables per change.
- `docs/rendering/performance.md`: culling, LOD, skinning, particles, terrain, foliage, Desert Homestead's rounds, Overgrown Street.
- [wiki Benchmark history](../../../wiki/Performance/Benchmark-History.md): dated numbers, never overwritten.

## Cloud container

4 vCPU Xeon (about 2.5 times slower than the owner's desktop for the frame), 15 GB of memory, lavapipe for Vulkan (no real GPU). Container numbers only compare with container numbers from the same session: main and a branch are run back to back with a shared target directory. GPU times from lavapipe are never reported as GPU performance.

## Added by this initiative

Each PI item adds its before and after here, with the machine and command.

### PI-1: dedicated server frame rate

Container, release builds of main `6801413` and the PI-1 branch, `axcenity-server <game> --insecure --no-port-map`, process CPU from `/proc/<pid>/stat` over 30 s after 8 s to settle; players are `axcenity-bots <game> --join 127.0.0.1:<port> --count 16` on the same machine, 12 s to join first. One run each unless noted; container noise is a few percent.

| Game | Players | Rate | Server CPU (% of a core) | Sent | Round trip p50 |
|---|---|---|---|---|---|
| `character` | 16 | 60, main | 14.2 | — | — |
| `character` | 16 | 60 | 14.4 | 403 KB/s | 19 ms |
| `character` | 16 | 30 | 9.7 | 407 KB/s | — |
| `character` | 16 | 20 | 8.2 | 415 KB/s | 32 ms |
| `part` | 0 | 60, main → idle 10 | 1.9 → 0.9 | — | — |
| `character` | 0 | 60, main → idle 10 | 3.4 → 2.0 | — | — |
| S10k | 0 | 60, main / 60 / idle 10 (two runs each) | 81.4, 80.3 / 79.9, 79.2 / 66.6, 69.5 | — | — |

S10k `--bench 600 --bench-clients 8` (two runs each, alternating): frame median main 11.02 / 11.49 ms, branch 11.18 / 10.80 ms; snapshot 1,024,035 bytes and 5,473 bytes a frame in both. Physics 5.2 to 5.5 and Network send 5.0 to 5.2 ms a frame in both.

### PI-1b: waking a resting server

Container, release builds of main `f648847` and the PI-1b branch, `axcenity-server crates/samples/projects/part --insecure --no-port-map --tick-rate 60 --idle-tick-rate 10`, 4 s to settle, then one `axcenity-bots --count 1 --seconds 1`; its summary's join time. Five servers each.

| Server | Idle rate | Join times (s) |
|---|---|---|
| main | 10 | 0.21, 0.21, 0.21, 0.21, 0.21 |
| PI-1b | 10 | 0.06, 0.06, 0.08, 0.06, 0.08 |
| main | none | 0.06, 0.06, 0.06, 0.08, 0.07 |
| PI-1b | none | 0.08, 0.08, 0.06, 0.06, 0.08 |

Eight bots 37 ms apart (three runs): the slowest join 0.21 to 0.23 s on main, 0.10 to 0.11 s with PI-1b. Idle CPU over 20 s (`/home/user/bin/idle-cpu.sh`): `part` 0.9 (main) and 1.0% (PI-1b) of a core, `character` 2.1 and 2.0%.

Memory over a long run (PI-1b branch, `character`, 8 bots for about 8 minutes, `--stats 60`): 531.8 MB at every minute (+0.02 MB against the first minute), Lua 1.26 → 1.28 MB, 255 Instances throughout and 111 once the bots left; 58 to 59 frames a second, frame p99 2.2 to 3.5 ms, 0 to 3 overruns a minute. An hours-long run is still to do (it needs a machine left alone).

### PI-7: streaming and teleport spikes

Container, release builds of the PI-1b merge base `f648847` (before) and the PI-7 branch (after), the streaming world (`axcenity-test --make-streaming`: 50,000 parts and 1,000 crates over 4 km, target radius 512, its `tour.server.lua` asking for a region and teleporting the character every 5 s), `axcenity-server <world> --bench 1800 --bench-clients 1 --no-port-map`, one run each, frame timeline from `AXCENITY_BENCH_TIMELINE`.

| | Median frame | p95 | Worst frame | Network send worst | 1% low | 0.1% low |
|---|---|---|---|---|---|---|
| Before | 4.78 ms | 6.23 ms | 42.04 ms | 40.28 ms | 71 fps | 31.6 fps |
| After | 4.73 ms | 6.16 ms | 14.55 ms | 12.57 ms | 106 fps | 79.9 fps |

Where the worst frames went, from laps inside Network send before the change: a full partition split for a character's spawn ForceField going (33 to 36 ms), and each teleport's tick (10 to 17 ms: about 2,700 `replicate::create`s at 2 µs, copying them again into 256-Instance messages 3.5 ms, going over the player's units 1 ms). After it, each teleport costs 6.5 to 8.4 ms over two or three frames. The steady cost left is the replicator's comparison (most of the 2.8 ms median Network send) and each player's tick (about 5 ms every 0.2 s: going over their units' members), recorded for PI-12 and PI-13.


### PI-13: scalability limits

Container (4 vCPU, lavapipe), release builds of `perf/scalability-limits` (on top of the PI-5 branch), 2026-11-29. One run each; the partition and draw rows are medians over their frames.

**The streaming partition** (`core/src/streaming/scaling_tests.rs`, `cargo test -p axcenity-core --release -- --ignored bench_partition_scaling --nocapture`, sizes from `BENCH_SIZES`): Models of 50 parts and Folders of 5,000, streaming on, medians of 21. Milliseconds.

| Parts | Units | Split from scratch | Refresh, nothing moved | One part moved | A Model reparented | A part added | Summary |
|---|---|---|---|---|---|---|---|
| 10,000 | 200 | 4.95 | 0.004 | 0.002 | 0.006 | 0.000 | 0.001 |
| 50,000 | 1,000 | 26.2 | 0.033 | 0.021 | 0.021 | 0.001 | 0.004 |
| 100,000 | 2,000 | 55.3 | 0.079 | 0.048 | 0.025 | 0.001 | 0.010 |
| 200,000 | 4,000 | 113 | 0.190 | 0.100 | 0.021 | 0.001 | 0.022 |
| 400,000 | 8,000 | 227 | 0.399 | 0.231 | 0.022 | 0.001 | 0.036 |

**The draw list and the renderer's CPU** (`player/src/bench_tests.rs` `bench_scaling_parts`, `cargo test -p axcenity-player --release -- --ignored bench_scaling_parts --nocapture --test-threads 1`): a grid of still parts with a street-level camera at one edge, High, 320 × 180 (so the GPU is out of it), the retained draw list on (the default), 10 frames after 3 of warm-up. Milliseconds of the frame's thread; sections under 0.5 ms at every size left out.

| Parts | Drawn / culled | Batches | Draw calls | Casters drawn | `build_draw_list` | Culling and batches | Uploads | Materials | Levels of detail | Renderer, all sections |
|---|---|---|---|---|---|---|---|---|---|---|
| 10,000 | 8,203 / 1,798 | 36 | 84 | 10,219 | 2.60 | 1.96 | 0.63 | 0.73 | 0.59 | 6.97 |
| 50,000 | 40,562 / 9,439 | 44 | 96 | 11,361 | 25.2 | 8.03 | 3.92 | 2.72 | 1.36 | 21.7 |
| 100,000 | 80,931 / 19,070 | 48 | 104 | 11,288 | 50.1 | 20.4 | 7.52 | 5.33 | 4.54 | 46.8 |
| 200,000 | 161,266 / 38,735 | 51 | 110 | 11,265 | 101 | 38.3 | 16.6 | 10.7 | 4.94 | 87.4 |

**Players on the streaming world** (`target/release/axcenity-server /home/user/streaming --bench 600 --bench-clients <n> --max-players 128 --no-port-map`, `AXCENITY_BENCH_TIMELINE` for 16 to 64; the world's `tour.server.lua` teleports every player at once every 5 s, so two teleport waves land in the 600 frames). Without `--max-players` the game's own `MaxPlayers` (8) turns the rest away, so the first 32 run was really 8.

| Players | Median frame | p95 | Worst | Network send median / worst | Physics median | 1% low | 0.1% low | Bytes a frame to all | Snapshot |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 4.71 ms | 6.31 | 13.5 | 2.73 / 11.4 | 1.85 | 99.6 fps | 74.3 | 988 | 171 KB |
| 8 | 5.20 | 10.7 | 36.3 | 3.14 / 34.2 | 1.90 | 34.8 | 27.5 | 8,045 | 179 KB |
| 16 | 5.39 | 16.2 | 65.3 | 3.31 / 63.0 | 1.87 | 19.6 | 15.3 | 16,386 | 187 KB |
| 32 | 6.69 | 28.5 | 162 | 4.37 / 159 | 2.12 | 9.5 | 6.2 | 33,975 | 205 KB |
| 64 | 8.74 | 53.0 | 283 | 6.21 / 280 | 2.26 | 5.0 | 3.5 | 73,466 | 239 KB |

From the timelines: every twelfth frame (the streaming tick, 0.2 s) costs about 0.75 ms a player in Network send, all on that one frame (26 to 29 ms at 32 players, 46 to 77 ms at 64); and the teleport wave's three frames cost 63 / 45 / 45 ms at 16 players, 129 / 88 / 85 at 32 and 280 / 178 / 174 at 64. See [matrix.md](matrix.md#pi-13-where-existing-systems-stop-scaling) for what each limit is.

### PI-12: players' streaming ticks and teleport waves

Container, release builds of `perf/scalability-limits` (before) and `perf/player-ticks` (after), run back to back in turn, two rounds each, the same command as PI-13's player rows (`--bench 600 --bench-clients <n> --max-players 128 --no-port-map` on the streaming world, whose tour teleports every player at once every 5 s). Averages of the two rounds. The container's run-to-run spread between two runs of the same build was up to 10% in the median at 64 players, so median changes under that are noise.

| Players | | Mean frame | Median | p95 | Worst | Network send median | 1% low | 0.1% low |
|---|---|---|---|---|---|---|---|---|
| 1 | before | 5.21 ms | 5.10 | 6.4 | 23.4 | 3.03 | 81.2 fps | 56.5 |
| 1 | after | 5.03 | 4.86 | 6.6 | 33.7 | 2.83 | 72.3 | 37.6 |
| 8 | before | 6.09 | 5.39 | 11.0 | 37.2 | 3.19 | 33.9 | 27.0 |
| 8 | after | 6.04 | 5.47 | 8.1 | 27.5 | 3.31 | 43.9 | 36.5 |
| 16 | before | 7.96 | 6.01 | 17.4 | 72.1 | 3.70 | 17.2 | 13.9 |
| 16 | after | 7.27 | 6.16 | 12.5 | 48.4 | 3.90 | 29.9 | 22.0 |
| 64 | before | 20.67 | 13.78 | 58.7 | 283.8 | 9.85 | 4.8 | 3.6 |
| 64 | after | 17.71 | 14.30 | 36.2 | 64.7 | 10.72 | 18.3 | 15.4 |

With one player nothing is spread, and the teleport frames are the same before and after; its worst frames are single frames of other work (a physics step of 28 and 42 ms, once each, in the before and the after runs), which the 0.1% low of 600 frames is. Spreading the ticks alone (the first build of the branch, before a tick looked only at what comes and goes) raised the median by 11 to 18% at 16 and 64 players, since every frame then carried a share of the ticks: each player's tick cost 0.6 ms in `reconcile` (0.19 of it choosing units, timed inside), and that's what the second change took out. What's left in the worst frames at 64 players: the frame every player's region request lands in (every player hurried at once, about 58 ms) and the frames of the wave's creates (43 to 63 ms).

### PI-8: stress scenes

Container, release build of `perf/stress-scenes` on top of `ddb6a7b`, 2026-11-29. Each scene written with `axcenity-test --make-stress <folder> --workload <w> --level <l>`, then `axcenity-test <folder> --bench 300` (the simulation alone, no drawing) and `xvfb-run -a axcenity-player --bench 300 --size 320x180 <folder>` (lavapipe). One run each. Medians in ms. The player's GPU times are lavapipe's, a CPU rasterizer, so they say nothing about a real GPU and aren't listed: every player run here was GPU-bound. GPU times are request R6.

The simulation (test runner), by frame step:

| Scene | Frame | Characters | Physics | Animation | 1% low |
|---|---|---|---|---|---|
| parts low (10,000) | 0.634 | 0.225 | 0.329 | 0.008 | 1,251 fps |
| parts mainstream (50,000) | 2.51 | 1.23 | 1.19 | 0.008 | 346 |
| parts high (100,000) | 5.03 | 2.55 | 2.39 | 0.009 | 136 |
| bodies low (1,000) | 2.15 | 0.162 | 1.74 | 0.009 | 310 |
| bodies mainstream (4,000) | 7.51 | 0.671 | 6.14 | 0.011 | 93 |
| bodies high (10,000) | 18.1 | 1.47 | 14.5 | 0.013 | 33 |
| lights low / mainstream / high | 0.091 / 0.095 / 0.117 | | | | |
| particles low / mainstream / high | 0.095 / 0.094 / 0.098 | | | | |
| characters low (100) | 0.662 | 0.030 | 0.090 | 0.494 | 670 |
| characters mainstream (400) | 2.38 | 0.051 | 0.123 | 2.12 | 198 |
| characters high (1,000) | 6.40 | 0.076 | 0.162 | 6.05 | 90 |

The player's frame thread (CPU only), by section:

| Scene | Frame thread | Largest sections | Items drawn | Draw calls |
|---|---|---|---|---|
| parts low | 6.64 | Culling and batches 2.48, Materials 0.77, Uploads 0.67 | 4,282 | 48 |
| parts mainstream | 20.7 | Culling and batches 8.06, Uploads 3.75, Materials 3.07 | 20,528 | 53 |
| parts high | 38.5 | Culling and batches 15.3, Uploads 7.66 | 40,665 | 57 |
| bodies low / mainstream / high | 1.81 / 3.36 / 6.40 | Culling and batches 0.31 / 0.94 / 2.03 | 554 / 1,940 / 4,723 | 7 / 8 / 9 |
| lights low / mainstream / high | 0.99 / 1.22 / 1.77 | Lights and sky 0.16 / 0.20 / 0.32 | 56 / 184 / 440 | 9 / 10 / 11 |
| particles low / mainstream / high | 3.56 / 4.04 / 4.44 | UI and particles 1.25 / 1.32 / 1.44 | 13 | 5 |
| characters low / mainstream / high | 1.33 / 2.48 / 3.95 | Culling and batches 0.23 / 0.79 / 1.82, Posing 0.08 / 0.20 / 0.37 | 120 / 390 / 918 | 20 / 24 / 24 |

What it shows:

- **Lights, particles and characters scale on the CPU.** A thousand lamps cost the frame thread 0.32 ms of lights; a million GPU particles 1.44 ms of UI and particles. Drawing 1,000 characters is 3.95 ms of frame thread, and their Animators 6.05 ms of the simulation (about 6 µs a character).
- **Bodies are physics**: 14.5 ms for 10,000 awake blocks, about 1.45 µs a body, linear.
- **Still parts cost the simulation, not only drawing.** With nothing moving, 100,000 anchored parts cost 2.55 ms in the Characters step and 2.39 ms in Physics, both linear (about 25 and 24 ns a part). Sampled with callgrind on parts low (`axcenity-test --bench 20`): the Characters step is the test's one player character, whose two ground and wall rays a frame (`character::standing_on`, `solid_hit`) each go through every part in the Workspace (`physics::query::candidates_at` visits each entry, checks its revision and tests its bounding ball; about 110 instructions a part a ray, 91% of the step); Physics is `Physics::sync_changes` looking at every part's revision to find what changed (about 65 instructions a part a frame). Both look at every part because nothing tells them which ones changed. The drawing side is PI-13's draw list and renderer limit (PI-16).

The brief's 128 and 256 clients, on the server after PI-12 (`axcenity-server /home/user/streaming --bench 600 --bench-clients <n> --max-players 300 --no-port-map`, the streaming world with its tour teleporting everyone every 5 s, one run each; the bots run on the same 4 vCPUs as the server):

| Players | Frame median | p95 | Worst | Network send median | Physics median | 1% low | Bytes a frame to all | Snapshot, all in after |
|---|---|---|---|---|---|---|---|---|
| 128 | 23.8 ms | 49.7 | 132.7 | 19.7 | 3.75 | 14.2 fps | 158 KB (1.24 KB a player) | 309 KB, 7 frames |
| 256 | 53.2 | 84.3 | 181.8 | 47.8 | 4.55 | 8.2 | 374 KB (1.46 KB a player) | 448 KB, 9 frames |

Every player stays in at both. Network send grows a little faster than the players from 128 to 256 (0.15 → 0.19 ms a player in the median); with PI-12's 64 (10.7 ms) the line is 0.17 ms a player. In the median, a 60 Hz frame (16.7 ms) fits 64 players of this world in the container (14.3 ms, PI-12) and not 128. How many fit on the owner's desktop isn't measured.

**The GPU side on the desktop (R6, 2026-11-29).** Fedora desktop (RX 9070 XT, RADV), `62075b43`, `axcenity-player --bench 600 --size 2560x1440 --graphics benchmarks/features/owner-ultra.json <scene>`, pinned to CPUs 0-7 and 16-23, each run in its own headless mutter (a 2560 × 1475 virtual monitor, so the window is exactly 2560 × 1440; every run drew at that size). One run each; none under 30 fps. Frame thread is the frame step's median less its present wait; video memory is the player's own (`drm-memory-vram` in fdinfo, the median of the run's second half, from a second pass whose frame rates matched within 1%, parts mainstream 9%).

| Scene | Average | 1% low | GPU frame | Largest GPU passes | Frame thread | Draw calls | Video memory | Bound |
|---|---|---|---|---|---|---|---|---|
| parts low | 552 fps | 364 | 1.61 ms | Scene 0.63, Shadows 0.39, Post 0.24 | 1.63 | 96 | 1,106 MB | GPU |
| parts mainstream | 77.4 | 55.0 | 3.48 | Scene 1.74, Prepass 0.69, Post 0.44 | 11.7 | 102 | 1,087 | CPU |
| parts high | 33.0 | 25.0 | 5.26 | Scene 2.71, Prepass 1.42, Post 0.51 | 27.1 | 110 | 1,087 | CPU |
| lights low | 562 | 383 | 1.45 | Scene 0.70, Post 0.25, Shadows 0.22 | 0.56 | 18 | 1,106 | GPU |
| lights mainstream | 524 | 348 | 1.56 | Scene 0.81, Post 0.25, Shadows 0.23 | 0.75 | 20 | 1,106 | GPU |
| lights high | 548 | 370 | 1.49 | Scene 0.74, Post 0.25, Shadows 0.23 | 0.97 | 22 | 1,106 | GPU |
| bodies low | 510 | 388 | 1.53 | Scene 0.56, Shadows 0.34, Post 0.26 | 1.83 | 14 | 1,106 | CPU |
| bodies mainstream | 183 | 137 | 2.63 | Scene 0.90, Shadows 0.73, Post 0.44 | 5.85 | 16 | 1,106 | CPU |
| bodies high | 53.8 | 37.0 | 2.95 | Shadows 0.98, Scene 0.97, Post 0.45 | 17.9 | 18 | 1,087 | CPU |
| particles low | 375 | 254 | 2.35 | GPU particles 1.07, Scene 0.56, Post 0.24 | 0.70 | 10 | 1,106 | GPU |
| particles mainstream | 275 | 202 | 3.38 | GPU particles 1.90, Scene 0.75, Post 0.24 | 0.87 | 10 | 1,133 | GPU |
| particles high | 155 | 143 | 6.34 | GPU particles 4.36, Scene 1.25, Post 0.25 | 0.99 | 10 | 1,133 | GPU |
| characters low | 624 | 442 | 1.33 | Scene 0.49, Post 0.27, Shadows 0.25 | 0.69 | 42 | 1,106 | GPU |
| characters mainstream | 526 | 438 | 1.48 | Scene 0.55, Post 0.29, Shadows 0.28 | 1.78 | 50 | 1,106 | CPU |
| characters high | 234 | 206 | 2.14 | Scene 0.83, Post 0.44, Shadows 0.34 | 4.19 | 50 | 1,087 | CPU |

What it shows: the GPU is never the limit past the light scenes. Still parts are the frame thread's (parts high 27.1 ms against a 5.3 ms GPU frame, of it Draw list 17.4 and Render 9.3: PI-13's draw list and renderer limit, now PI-16 in the frame-thread thread), bodies are physics (17.9 ms at high), and a thousand characters still run at 234 fps. A thousand lamps barely move the GPU frame (1.45 → 1.56 ms) and a million GPU particles are its heaviest load (4.36 of 6.34 ms). Video memory stays about 1.1 GB in every scene. Each run's report and log: the desktop's `axc-pi-new/target/stress-reports/`. The reports' Machine line said "16 cores, 16 threads" of the 32-thread processor because it read the pinned process's threads: it now names the computer's threads and the run's apart ("16 cores, 32 threads (16 for this run)", `Machine::cpu_logical`).

### PI-17: the World's revision log and the query ball tree

Container, release build of `perf/change-journal` on top of `b7eeaa7` (PI-8), against `b7eeaa7` itself, 2026-11-29. `axcenity-test <stress scene> --bench 300`, the two builds run one after the other per scene (order swapped every other round in the last four bodies rounds). Medians of each run's frame-step median, ms; the number of runs is in brackets.

| Scene | Frame before → after | Characters | Physics | 1% low |
|---|---|---|---|---|
| parts low (10,000 still) [2] | 0.621 → 0.096 | 0.228 → 0.021 | 0.309 → 0.042 | 985 → 6,170 fps |
| parts mainstream (50,000) [2] | 2.55 → 0.089 | 1.25 → 0.018 | 1.20 → 0.042 | 273 → 5,465 |
| parts high (100,000) [3] | 4.83 → 0.097 | 2.43 → 0.020 | 2.29 → 0.046 | 131 → 3,846 |
| characters high (1,000) [3] | 6.29 → 6.23 | 0.075 → 0.055 | 0.147 → 0.127 | 88 → 82 |
| S10k [2] | 6.63 → 6.58 | 0.433 → 0.438 | 4.97 → 4.92 | 72 → 69 |
| bodies low (1,000 falling) [3] | 2.14 → 2.17 (+1.4%) | 0.163 → 0.167 | 1.75 → 1.76 | 325 → 352 |
| bodies mainstream (4,000) [7] | 7.22 → 7.34 (+1.7%) | 0.61 → 0.63 | 5.93 → 5.99 (+1.0%) | 81 → 76 |
| bodies high (10,000) [7] | 18.55 → 19.53 (+5.3%) | 1.55 → 1.60 | 15.15 → 15.55 (+2.7%) | 28.0 → 26.7 |

With nothing moving, a frame no longer grows with the parts: the physics sync looks at what the log names and one character's two rays search the ball tree (100,000 parts: 4.8 → 0.10 ms). With thousands of bodies falling, both fall back to walking every part, so what's left is the log's note on every revision. Callgrind counts that exactly: bodies mainstream (20 frames) 6.634 → 6.661 billion instructions (+0.4%), bodies high (15 frames) 15.588 → 15.679 billion (+0.6%), all of it in `set_known_property` under physics' write-back (+2.7% of `Physics::step`). The container's wall clock moved more than that and from session to session: an earlier pair of rounds of the same note path measured bodies high 17.95 → 17.91 (−0.2%) and mainstream +0.4%, so its ±5% isn't this change's to claim. A pinned A/B on the desktop decides it (request R7) before the PR merges; above the 3% median threshold there, it goes to Paul as a trade-off.

**On the desktop (R7, 2026-11-29).** Fedora desktop, `axcenity-test <scene> --bench 600` pinned to CPUs 0-7 and 16-23, base `b7eeaa70` (PI-8) against `62075b43` (PI-17's `74e4111c` and the PI-9 report commit, which doesn't touch the test runner), four rounds a scene with the order swapped each round. Medians of the four rounds, ms:

| Scene | Frame before → after | Physics | Characters | p99 | 1% low |
|---|---|---|---|---|---|
| bodies low (1,000 falling) | 0.690 → 0.701 (+1.7%) | 0.515 → 0.528 (+2.5%) | 0.054 → 0.054 | 0.998 → 1.008 | 982 → 975 fps |
| bodies mainstream (4,000) | 2.625 → 2.590 (−1.3%) | 1.989 → 1.953 (−1.8%) | 0.207 → 0.203 | 3.79 → 3.75 | 255 → 259 |
| bodies high (10,000) | 7.689 → 7.664 (−0.3%) | 6.190 → 6.218 (+0.4%) | 0.645 → 0.637 | 14.34 → 14.14 | 68.0 → 68.7 |
| parts high (100,000 still) | 1.309 → 0.028 (−98%) | 0.446 → 0.0046 | 0.822 → 0.0084 | 1.44 → 0.070 | 209 → 195 |

Falling bodies are within ±1.7%, under the 3% threshold and inside each scene's own spread (the base's four rounds span about ±3% at low; the builds' ranges overlap in every bodies scene), as callgrind's +0.4 to +0.6% said. Still parts: 1.31 → 0.03 ms a frame. Parts high's 1% low is the six slowest of 600 frames, and both builds have one or two frames of about 20 ms in Characters (19.3 and 21.1 ms at most; 0.1% low 47 fps in both), so it says nothing about the change; its p99 fell 1.44 → 0.07 ms. Every run's first frame took about 267 ms in both. Per-run tables: the desktop's `axc-pi-new/target/r7/tables.md`.

### PI-12's rest: the server's work per player

Container, release builds of `origin/main` at `26b099a` (before) and `perf/replicator` (after), run one after the other, two rounds each, `axcenity-server <streaming world> --bench 600 --bench-clients <n> --max-players 300 --no-port-map` (the world's tour teleports every player every 5 s). Averages of the two rounds, ms.

| Players | | Network send median | Frame median | Frame mean | Network send p95 | 1% low | Average |
|---|---|---|---|---|---|---|---|
| 64 | before | 7.47 | 8.81 | 13.06 | 30.2 | 18.7 fps | 76.7 fps |
| 64 | after | 4.98 | 6.31 | 9.58 | 24.0 | 24.0 | 104.4 |
| 128 | before | 18.06 | 20.26 | 26.42 | 44.7 | 14.4 | 38.1 |
| 128 | after | 7.93 | 9.74 | 15.99 | 32.0 | 18.5 | 62.6 |

The bytes sent are the same before and after to the byte (73,622 a frame to all at 64 players, 158,261 at 128). Where it went, by callgrind (32 bots, the difference of a 100- and a 300-frame run so the joins drop out): Network send was 41.6 million instructions a frame, 18.0 million of them each player's `MotionSender::frame` comparing every part they have with what they were sent; with the first two changes (a part they have exactly that hasn't moved skipped first; `wanted_units` testing a far unit's distance before looking it up) 27.6 million, the motion 7.4 million. The third, the motion looking only at revised and unsettled parts, took most of the rest at 128 players, where each player has the most parts. What's left per frame: `Replicator::frame_at` (about 12 million instructions on this world, once a frame whatever the players), each player's streaming tick (`Streams::for_peer`, about 0.45 million a player) and the teleport waves' frames (the p95).

### PI-12: the server's fixed cost a frame

Container, release builds of `origin/main` at `0a07d6a` (before) and `perf/replicate-changed` (after), run one after the other, two rounds each, `axcenity-server <streaming world> --bench 600 --bench-clients <n> --max-players 128 --no-port-map` (the world's tour teleports every player every 5 s). Averages of the two rounds, ms.

| Players | | Network send median | Network send p95 | Frame median | Frame mean | 1% low | Average |
|---|---|---|---|---|---|---|---|
| 1 | before | 2.87 | 4.09 | 3.88 | 4.00 | 92.6 fps | 249.9 fps |
| 1 | after | 0.18 | 0.53 | 1.04 | 1.21 | 114.7 | 831.6 |
| 32 | before | 3.96 | 19.17 | 5.16 | 7.04 | 32.1 | 142.0 |
| 32 | after | 1.20 | 14.89 | 2.32 | 3.83 | 38.7 | 261.1 |

The bytes sent are the same (988 a frame at one player, 34,006 at 32; the snapshot 171,062 and 204,642 bytes). Where it went, by callgrind of Network send alone (one player, 300 frames): `Replicator::frame_at` compared every one of the about 51,000 Instances sent with what was sent of it, `LagHistory::record` read every part's motion revision and `owned_parts` every part's revision, each about 2 million instructions a frame. Each now takes the Instances `World::revised_since` names (PI-17's log). The first build did that only while the tree stayed the same, and read the whole world on a tree change as before: that frame (the second teleport's, frame 538) became the worst, Network send 8.4 to 10.0 → 12.9 to 14.2 ms, because the world was no longer read every frame and so was cold in memory (timed inside: 13 ms in the replicator, 5 of them its walk). So a tree change is worked out from the log too: the replicator lists what's sent again, creates what came and destroys what went, and the ownership cache catches up from the Workspace's moves; that frame is back to 8.7 to 9.6 ms. The 0.1% low (the one worst of 600 frames) is unchanged within its noise: 76.9 / 60.8 before, 77.3 / 47.2 after at one player (the 47.2 run's worst frame was a single 21 ms one outside the teleports), 27.4 / 29.2 against 27.8 / 28.8 at 32.

### R4: the disk pipeline cache on the desktop (PI-3)

Fedora desktop (Ryzen 9 9950X3D, RX 9070 XT, Mesa 26.2.7 RADV), `origin/main` at `f64884729`, run by the realism thread, 2026-11-29; tables and every case's report: https://claude.ai/artifact/1fAQG36gVook4JZd3iL4YA. Two runs a case.

| Case | Desert Homestead: pipelines ready | first frame | S10k: pipelines ready |
|---|---|---|---|
| Mesa's cache warm, ours off | 211 / 161 ms | 0.73 to 0.90 s | about 140 ms |
| Mesa's cache warm, ours empty | 159 / 154 | the same | about 140 |
| Mesa's cache warm, ours loaded | 147 / 145 | the same | about 140 |
| Mesa's cache off, ours loaded | about 145 | about 1.15 s | |
| both off | about 5.7 s | 11.96 / 11.99 s launch to first frame | 11.22 / 11.19 s |

Ours is one 3.8 MB file per adapter, loaded in 3 to 4 ms. It matters only when the driver's own shader cache is cold or off (a driver update, a cleared cache): then it saves about 10 seconds of the first start. Warm, the first frame waits on assets, not pipelines.

### R5: dynamic resolution at 4K on the desktop (PI-4)

Fedora desktop, `62075b43`, a cooked copy of Desert Homestead frozen from the owner's project (2026-11-29 17:00) flying its tour, `axcenity-player --bench 1800 --bench-report <folder> --size 3840x2160 --graphics <file>`, pinned to CPUs 0-7 and 16-23, in a headless mutter (3840 × 2195 virtual monitor; every run drew at exactly 3840 × 2160). Three settings: `benchmarks/features/owner-ultra.json` as is (native), with `"render_scale": 0.75` (fixed), and with `"dynamic_resolution": {"target_fps": 90, "min_scale": 0.5, "max_scale": 1.0}` (dynamic). Round 1 native, fixed, dynamic; round 2 the other way. Every run GPU-bound. Upscaled results, so apart from native:

| Run | Average | 1% low | GPU frame median | GPU frame p95 | Render scale (report) |
|---|---|---|---|---|---|
| native 1 / 2 | 95.4 / 94.7 fps | 75.3 / 74.8 | 9.66 / 9.75 ms | 12.84 / 12.93 | 1.00, native |
| fixed 0.75, 1 / 2 | 128.6 / 128.2 | 103.9 / 103.4 | 7.32 / 7.34 | 9.10 / 9.11 | 0.75, fixed |
| dynamic, 1 / 2 | 108.4 / 108.6 | 92.3 / 91.7 | 8.90 / 8.87 | 10.18 / 10.22 | 0.897 average, dynamic |

`axcenity-bench-check --compare` of native against dynamic (it flags the pair "not measured alike", by scaling and settings, as it should): average +13.6% and +14.7%, 1% low 75.3 → 92.3 (+22.6%), 0.1% low 74.4 → 87.9, frame p95 13.05 → 10.39 ms, p99 13.20 → 10.69, spread 1.89 → 0.83 ms; GPU frame mean −12.2% and −13.0% (Scene −17%, screen-space reflections −23%, ambient occlusion −15%, clouds −16%, prepass −11%, post −7%; shadows and volumetric fog, which don't follow the screen's size, unchanged). CPU, draw calls and counts the same; memory 2,914 → 2,890 MB.

It holds the target: the 1% low stays above 90 fps where native drops to 75. The scale (worked out from ambient occlusion's time against native's at the same camera, which reads the fixed run as 0.742 and the dynamic runs' mean as 0.898 against the report's 0.897) took the same path in both dynamic runs, about eight steps in 1,800 frames: up to 0.90 by frame 40, 0.85 from about 470, 0.80 from 750, then back up to 1.00 in 5% steps 12 to 17 frames apart around 1,150 to 1,190 (the controller's twelve-reading window), with no back-and-forth. A 10 fps screen recording of a third run showed no pumping at normal viewing; at 2× zoom, one captured frame at the 0.90 → 0.85 step is crisper than those around it (TAA's history starting again at the new size), then a little softer for about a second: a one-frame flicker of detail, not a change of size or blur. The recording sees one frame in ten, so other one-frame events can't be ruled out. The timeline had no render scale then; its counts file now has one (`render scale`, `docs/benchmarks.md`). Reports, timelines, comparisons and stills: the desktop's `axc-pi-new/target/r5/`.

### R8: the frame's thread at 1280 × 720 on the desktop

Fedora desktop, base `f61a220` against the 720p cuts at `7bd536e` (the "Cut frame thread cost at 720p" thread's PR), the same cooked frozen copy of Desert Homestead, `python3 benchmarks/cross-engine/homestead/run.py --engine axcenity --what stills --size 1280x720` (pinned by `run.py` to CPUs 0-7 and 16-23, 1,800 frames a view) in a headless mutter (1280 × 755 monitor; every run drew at 1280 × 720), three alternating rounds. Medians of the three, base → new:

| View | fps | 1% low | Frame thread | Render step | Draw list | GPU frame | Bound |
|---|---|---|---|---|---|---|---|
| hero | 232.7 → 237.4 | 176.1 → 179.8 | 4.115 → 3.509 ms (−14.7%) | 3.363 → 3.132 | 0.641 → 0.266 | 4.050 → 4.049 | GPU → GPU |
| mailbox | 240.8 → 241.7 | 179.8 → 180.9 | 3.787 → 3.289 (−13.2%) | 3.042 → 2.918 | 0.636 → 0.262 | 3.978 → 3.978 | GPU → GPU |
| porch | 244.9 → 268.6 | 182.6 → 182.7 | 3.943 → 3.308 (−16.1%) | 3.177 → 2.933 | 0.647 → 0.267 | 3.554 → 3.564 | GPU → GPU |
| truck | 233.4 → 249.8 | 179.5 → 183.1 | 4.146 → 3.550 (−14.4%) | 3.380 → 3.171 | 0.645 → 0.268 | 3.809 → 3.832 | GPU → GPU |
| windmill | 246.2 → 283.5 | 189.3 → 191.1 | 3.911 → 3.361 (−14.1%) | 3.151 → 2.990 | 0.649 → 0.260 | 3.305 → 3.293 | CPU → GPU |
| crane | 208.0 → 235.8 | 173.9 → 176.1 | 4.683 → 4.097 (−12.5%) | 3.902 → 3.705 | 0.663 → 0.272 | 3.922 → 3.909 | CPU → GPU |

The frame's thread is 0.5 to 0.6 ms shorter in every view, most of it the Draw list stage (−58 to −60%), then Posing (−48 to −63%), levels of detail (−9 to −21%), uploads (−7 to −15%) and submit (−4 to −29%) inside Render. The GPU frame, draw calls, triangles and video memory are the same. Every view is now held by the GPU (load 96 to 100%), so the frame rate rose most where the CPU had held it (windmill +15%, crane +13%). Every section's table: the desktop's `axc-ft-new/target/r8-tables.md`.

### R9: the ray traced scene's build, step by step (PI-18)

Fedora desktop, `954f627` (PI-18's split, #497), `axcenity-player --bench <frames> --bench-report <folder> --size 2560x1373 --graphics <file>`, pinned to CPUs 0-7 and 16-23, each run in its own headless mutter (every run drew at exactly 2560 × 1373). Settings: RP2's `gi-high-hw.json` (owner-ultra with `ray_tracing` and `ray_traced_global_illumination: High`) and the same with GI Off. Scenes as RP2: Overgrown Street at the spawn (900 frames), Desert Homestead's tour (3,600) and its hero view (900). Each scene with `AXCENITY_RAY_STEP_TIMES=1`, without, without, with, then GI Off once. Means of each run's pass, ms:

| | Overgrown spawn | Homestead tour | Homestead hero |
|---|---|---|---|
| Acceleration structures, without the switch | 1.694, 1.692 | 1.928, 1.929 | 0.464, 0.464 |
| with it | 1.703, 1.710 | 2.143, 2.146 | 0.488, 0.485 |
| bending | 0.11 | 0.04 | 0.03 |
| new meshes | 0.003 | 0.02 | 0.003 |
| posed and bent | **1.34** | 0.32 | **0.25** |
| still groups | 0.003 | **1.55** | 0.003 |
| TLAS | 0.25 | 0.21 | 0.19 |
| traced instances, bent, posed | 113,893, 1,386, 9 | 15,947, 76, 0 | 15,378, 87, 0 |
| moving triangles a frame | 446,680 | 21,790 | 8,782 |
| traced groups, groups built a frame | 212, 0 | 125, **12** | 119, 0 |
| TLAS rebuilt | every frame | every frame | every frame |
| GPU frame, GI On against Off | 25.7 against 23.0 (+2.69) | 8.39 against 5.93 (+2.45) | 7.44 against 6.56 (+0.87) |
| Ray traced GI pass | 1.27 | 0.44 | 0.31 |

The steps add up to the pass within 0.01 ms. The switch itself costs 0.01 to 0.02 ms in the still views and 0.21 ms in the tour (the groups' builds no longer overlap the copies'), so totals come from the runs without it. Each scene's cost is mostly one step: in Overgrown Street the swaying plants' bent copies (1,386 a frame, 447,000 triangles), in the tour the still groups built again as the camera flies (12 a frame; none in a still view), and at hero the bent copies and the TLAS, which is built again every frame because the bent copies change. GI On's cost over GI Off is close to RP2's (+2.25, +2.35, +0.78 there, its windows not quite the same size). Logs and reports: the desktop's `axc-rt-steps/target/r9/`.


### R10: still groups chosen by their own square (PI-18, #501)

Fedora desktop, `3e5c200` (#501), R9's three scenes, commands, window and pinning, `gi-high-hw.json`. Before is the same build with `AXCENITY_RAY_GROUPS_BY_ITEM=1` (each item's own distance, as before #501). Four runs each way with `AXCENITY_RAY_STEP_TIMES=1`, alternating, then two each way without it for totals. Medians, before → after, ms:

| | Overgrown spawn | Homestead tour | Homestead hero |
|---|---|---|---|
| Acceleration structures, without the switch | 1.697 → 1.667 | 1.935 → 1.883 | 0.465 → 0.469 |
| with it | 1.695 → 1.689 | 2.149 → 2.099 | 0.486 → 0.491 |
| still groups (mean, p95 in the tour) | 0.003 both | 1.549 / 3.10 → 1.506 / 3.12 | 0.003 both |
| posed and bent | 1.337 both | 0.320 both | 0.247 → 0.250 |
| TLAS | 0.238 → 0.230 | 0.209 → 0.202 | 0.196 → 0.198 |
| groups built a frame | 0 both | 12 → 8 | 0 both |
| traced groups | 212 → 146 | 125 → 92 | 119 → 96 |
| traced instances | 113,893 both | 15,947 both | 15,378 both |
| Ray traced GI pass | 0.916 → 0.883 | 0.312 → 0.307 | 0.250 → 0.236 |
| GPU frame | 25.99 → 25.79 | 8.55 → 8.49 | 7.70 → 7.69 |
| fps, 1% low | 33.6, 31.5 → 33.2, 30.4 | 114.2, 76.7 → 115.0, 77.3 | 126.5, 115.8 → 126.6, 110.8 |

On the tour, groups built drop only 12 → 8 a frame and the still-groups step 1.55 → 1.51 ms (its p95 stays about 3.1 ms): the container's 40-frame flight (404 → 14) doesn't carry over, because the tour's camera is faster and covers more ground, so squares still split and merge often. The fewer, bigger groups cost the rays nothing measurable (GI 0 to −0.03 ms). The 1% lows of the still views moved −3.5% and −4.3%, inside the 5% threshold, with their GPU frames unchanged, so they are read as noise. `gi-high-hw.json` traces only GI, so no other ray pass is compared. Tables and reports: the desktop's `axc-rt-groups/target/r10/`.

### R11: still parts in shared groups on the desktop (PI-16)

Fedora desktop, base `6743fef1` against PI-16 at `be8fe366` (#503's head before its rebase), each built in its own worktree, pinned, `benchmarks/features/owner-ultra.json`. Stress scenes: `axcenity-player --bench 600 --size 2560x1440` (every run drew at 2560 × 1405), two rounds a build, the order swapped; medians, fps with its range. The third column is the new build with `AXCENITY_GROUP_STILL_PARTS=off`.

| `parts mainstream` (50,000 still parts) | Base | Grouped | Grouping off |
|---|---|---|---|
| fps | 81.2 (79.5 to 82.9) | 386.2 (385.8 to 386.5) | 78.8 (77.0 to 80.5) |
| 1% low | 56.6 | 149.6 | 53.2 |
| Frame thread | 10.80 ms | 1.32 | 10.90 |
| Draw list stage | 7.56 | 0.08 | 7.55 |
| Render stage | 3.08 | 1.15 | 3.19 |
| Materials, Uploads, Culling and batches | 0.64, 0.40, 0.96 | 0.05, 0.00, 0.46 | 0.63, 0.58, 0.96 |
| GPU frame | 3.98 | 2.15 | 3.99 |
| Draw calls, bound | 102, CPU | 102, GPU | 102, CPU |

| `parts high` (100,000 still parts) | Base | Grouped | Grouping off |
|---|---|---|---|
| fps | 33.4 (32.8 to 33.9) | 300.4 (300.2 to 300.7) | 33.7 (33.5 to 33.9) |
| 1% low | 25.7 | 78.1 | 25.5 |
| Frame thread | 26.64 ms | 2.13 | 26.35 |
| Draw list stage | 17.39 | 0.17 | 17.98 |
| Render stage | 9.13 | 1.86 | 7.65 |
| Levels of detail, Materials, Uploads, Culling and batches | 1.02, 1.29, 0.88, 3.70 | 0.16, 0.08, 0.00, 0.83 | 0.49, 1.27, 1.56, 2.96 |
| GPU frame | 7.40 | 2.80 | 6.69 |
| Draw calls, bound | 110, CPU | 110, GPU | 110, CPU |

The frame's thread is 8 to 12 times shorter and both scenes are now held by the GPU; with grouping off the build matches the base.

Desert Homestead's six stills at 1280 × 720, as R8 (`run.py`, three runs a build, alternating), base → grouped:

| View | fps | 1% low | Frame thread | Draw list | GPU frame |
|---|---|---|---|---|---|
| hero | 232.5 → 232.7 | 179.6 → 185.0 | 3.450 → 3.477 ms | 0.269 → 0.241 | 4.14 → 4.14 |
| mailbox | 237.8 → 237.5 | 186.3 → 183.5 | 3.260 → 3.257 | 0.270 → 0.247 | 4.04 → 4.05 |
| porch | 264.5 → 264.4 | 187.9 → 188.1 | 3.294 → 3.303 | 0.273 → 0.247 | 3.62 → 3.62 |
| truck | 247.7 → 247.7 | 179.6 → 187.9 | 3.522 → 3.541 | 0.268 → 0.242 | 3.86 → 3.86 |
| windmill | 284.3 → 284.5 | 200.7 → 198.9 | 3.233 → 3.215 | 0.264 → 0.234 | 3.35 → 3.35 |
| crane | 237.2 → 235.8 | 177.7 → 178.9 | 4.002 → 4.050 | 0.276 → 0.246 | 4.02 → 4.01 |

Every view is GPU-bound in both. The Draw list stage is about 0.03 ms shorter and Uploads 0.01 to 0.05; encoding rises about 0.04 to 0.05 ms and After the frame about 0.02, so the frame's thread stays within ±0.05 ms of the base.

### R12: half the bent plants' bundles built each frame (PI-18, #505)

Fedora desktop, `87ed64a` (#505's `4f6535f` with main merged), R9's commands, window and pinning, `gi-high-hw.json`. Before is the same build with `AXCENITY_BEND_EVERY_FRAME=1`. Four runs each way with `AXCENITY_RAY_STEP_TIMES=1`, alternating, then two each way without it. Medians, before → after, ms:

| | Overgrown spawn | Homestead hero |
|---|---|---|
| Acceleration structures, without the switch | 1.662 → **1.147** | 0.463 → 0.426 |
| with it | 1.686 → 1.170 | 0.490 → 0.460 |
| posed and bent (mean, p95) | 1.334, 1.35 → **0.818, 0.98** | 0.244 → 0.210 |
| bending, new meshes, still groups, TLAS | 0.107, 0.003, 0.003, 0.232 both | unchanged |
| traced bundles, built a frame | 74, 74 → 74, 38 | 26, 26 → 26, 15 |
| traced bent | 1,386 both | |
| moving triangles a frame | 446,680 → 334,145 | 8,782 → 5,808 |
| Ray traced GI pass | 0.882 → 0.877 | 0.232 → 0.233 |
| frame thread's Ray scene section | 9.26 → 9.24 | |
| GPU frame | 25.77 → 25.15 | 7.66 → 7.63 |
| fps, 1% low | 32.7, 30.6 → 32.7, 30.7 | 127.0, 116.2 → 127.6, 116.3 |

In Overgrown Street the pass drops 0.52 ms (−31%) and the GPU frame 0.62 ms, but fps doesn't move: the frame's thread is the limit there, and its Ray scene section alone is 9.2 ms. Posed characters (9) are still built every frame, so posed and bent doesn't halve. Leaves' shadows in motion (Overgrown spawn and canopy at 2560 × 1440, ray traced shadows Medium added, wind on, frames 100 to 119, before against after): the pictures differ by 0.017 and 0.003 levels on average, no pixel by more than 16, and the change from frame to frame is the same each way (0.362 and 0.264), so no trail shows. Tables: the desktop's `axc-bent/target/r12/tables.md`.

### R13: the frame thread's Ray traced scene section, step by step (PI-18, #511)

Fedora desktop, `e2e379d` (#511), Overgrown Street at the spawn, R9's GI On run (`gi-high-hw.json`, 2560 × 1373 headless mutter, pinned) with `AXCENITY_RAY_STEP_TIMES=1`: two runs, then one with `ray_traced_shadows: Medium` added. Median / p95, ms:

| step | GI, run 1 | GI, run 2 | GI and shadows |
|---|---:|---:|---:|
| wanted items | 2.304 / 2.449 | 2.325 / 2.483 | 2.205 / 2.384 |
| mesh BLASes | 0.719 / 0.737 | 0.692 / 0.709 | 0.684 / 0.708 |
| bending | 0.420 / 0.438 | 0.426 / 0.444 | 0.414 / 0.436 |
| still groups | 1.641 / 1.915 | 1.654 / 1.910 | 1.643 / 1.886 |
| layout | 0.940 / 0.968 | 0.948 / 0.982 | 0.967 / 1.003 |
| tables | 1.310 / 1.462 | 1.319 / 1.512 | 1.331 / 1.499 |
| TLAS instances | 0.071 / 0.078 | 0.070 / 0.075 | 0.070 / 0.076 |
| recording | 1.926 / 2.193 | 1.878 / 2.054 | 1.896 / 2.098 |
| after | 0.015 | 0.015 | 0.014 |
| **Ray traced scene section** | **9.388** / 9.877 | 9.356 / 9.813 | 9.250 / 9.699 |
| frame thread, all sections | 28.13 | 28.26 | 27.42 |
| fps, 1% low | 32.5, 30.6 | 32.3, 29.3 | 33.1, 30.9 |
| GPU frame | 25.88 | 25.95 | 23.78 (ray traced shadows 5.94) |

113,893 traced items, 146 groups, 74 bundles (38 built a frame); CPU-bound in every run. No step dominates: the section is per-item work spread over every step (about 80 ns an item in all), and a third of the frame's thread. Outside it: Culling and batches 4.4, Encoding 2.3, Materials 2.1 to 2.3, Motion history 1.9, Levels of detail 1.7, Submit 1.2, After the frame 1.1. Tables: the desktop's `axc-ray-cpu/target/r13/tables.md`.

### Cloud: the frame thread's per-item work cut (PI-18, after #511)

Cloud container (4 vCPU, lavapipe), `bench_ray_scene_preparation` (`renderer/tests/ray_scene_bench.rs`: 24,475 traced items, 92 groups, 11 bundles, 458 bent; 40 measured frames), release, `e2e379d` against this change, alternated three times. Median of each run, ms:

| step | before (`e2e379d`) | after |
|---|---|---|
| wanted items | 1.886, 1.918, 2.043 | 2.163, 2.226, 2.332 |
| mesh BLASes | 0.445, 0.429, 0.458 | 0.351, 0.326, 0.370 |
| bending | 0.475, 0.462, 0.493 | 0.497, 0.477, 0.523 |
| still groups | 1.658, 1.672, 1.711 | 1.620, 1.595, 1.734 |
| layout | 0.763, 0.740, 0.757 | 0.733, 0.729, 0.790 |
| tables | 1.902, 1.781, 1.948 | 0.932, 0.955, 1.017 |
| TLAS instances | 0.026, 0.026, 0.028 | 0.026, 0.025, 0.026 |
| recording | 0.176, 0.155, 0.174 | 0.149, 0.150, 0.152 |
| **Ray traced scene section** | **7.427, 7.198, 7.698** | **6.695, 6.730, 7.147** |

The section drops about 0.6 ms (−9%, median of runs 7.43 → 6.73). Tables halve; wanted items grow by 0.3 ms because the surfaces of items outside groups are now worked out there, once, rather than while the tables are written. The lavapipe GPU shares these cores, so only the desktop (R14) says what Overgrown Street gains.

### R14: the per-item cut in Overgrown Street (PI-18, #512)

Fedora desktop, before `e2e379d` (#511) against after `f27c9de` (#512's first commit), each in its own worktree; Overgrown Street at the spawn, `gi-high-hw.json`, 2560 × 1373 headless mutter, `AXCENITY_RAY_STEP_TIMES=1`, three runs each alternated, pinned. Median of the runs' medians / p95, ms:

| step | before | after |
|---|---:|---:|
| wanted items | 2.296 / 2.479 | 1.852 / 2.034 |
| mesh BLASes | 0.579 / 0.604 | 0.742 / 0.765 |
| bending | 0.420 / 0.435 | 0.432 / 0.445 |
| still groups | 1.627 / 1.891 | 1.646 / 1.833 |
| layout | 0.937 / 0.966 | 0.936 / 0.967 |
| tables | 1.295 / 1.512 | 1.255 / 1.403 |
| TLAS instances | 0.071 / 0.076 | 0.073 / 0.084 |
| recording | 1.902 / 2.177 | 1.976 / 2.335 |
| **Ray traced scene section** | **9.208** | **9.083** |
| Materials | 2.116 | 2.296 (+8.5%) |
| Motion history | 1.853 | 1.945 (+4.9%) |
| After the frame | 1.120 | 1.173 (+4.8%) |
| frame thread, all sections | 27.94 | 28.13 |
| fps, 1% low | 32.55, 30.23 | 32.45, 30.30 |
| GPU frame | 25.88 | 25.92 |

113,893 traced items both; 13,894 TLAS instances (after). It doesn't pass: the section drops only 0.12 ms (the cloud's field said 0.70), and three sections it doesn't touch rose by more than 3%. Wanted items gained 0.44 ms, but the mesh lookup remembered for a run of one mesh lost 0.16 (Overgrown's items alternate meshes, so the run's branch can't be foreseen, where the cloud's field had runs of 1,550), and the cut-out rows by look saved nothing here. The wanted list also wrote each item's surface slot (36 bytes) twice a frame though nothing read it: about 8 MB of fresh memory a frame, the likeliest cause of the other sections' rise. The second commit took the mesh memo out and kept surfaces only while the Path Traced view reads them; R14b ran again on it. Tables: `/mnt/project-files/perf-results/r14-ray-scene-items.md`, the desktop's `axc-ray-items/target/r14/table.md`.

### R14b: the per-item cut again, at `d38bfbd` (PI-18, #512)

As R14, after `d38bfbd`. Median of the runs' medians, ms:

| | before (`e2e379d`) | after (`d38bfbd`) |
|---|---:|---:|
| wanted items | 2.250 | 1.810 |
| mesh BLASes | 0.555 | 0.741 |
| tables | 1.285 | 1.271 |
| recording | 1.873 | 1.927 |
| all steps | 9.046 | 8.866 |
| **Ray traced scene section** | **9.048** | **8.986** |
| Materials, Motion history | 2.138, 1.855 | 2.138, 1.854 |
| After the frame | 1.044 | 1.111 (+6.4%) |
| frame thread | 27.696 | 27.674 |
| fps, 1% low | 32.87, 30.81 | 32.92, 30.81 |
| GPU frame | 25.75 | 25.87 |

Materials and Motion history are back (the 8 MB of surface slots was their cause), but the mesh step still gives back 0.19 ms of the 0.44 the wanted items save, the section moves 0.06 ms and the frame nothing, and After the frame is 0.07 ms over. So the per-item changes were taken out of #512: it keeps the bench, `TLAS instances` and these records. Tables: `/mnt/project-files/perf-results/r14b-ray-scene-items.md`, the desktop's `axc-ray-items/target/r14b/table.md`.

### R15: more items in still groups (PI-18, measuring switch)

Fedora desktop, `perf/ray-grouped-triangles` at `bc402a24`, R9's scenes and window, `gi-high-hw.json`, pinned; each limit twice with `AXCENITY_RAY_STEP_TIMES=1` and once without, alternating:

| | Overgrown 256 | 1024 | 4096 | 16384 | Homestead tour 256 | 1024 | 4096 | 16384 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| TLAS instances | 13,894 | 4,334 | 2,088 | 2,728 | 1,820 | 514 | 225 | 206 |
| Ray traced scene section | 9.19 | 9.10 | 9.14 | 9.23 | 1.52 | 1.63 | 1.65 | 1.65 |
| frame thread | 27.99 | 27.48 | 27.57 | 27.62 | 5.16 | 5.30 | 5.32 | 5.34 |
| Acceleration structures | 1.14 | 1.11 | 1.09 | 1.12 | 1.77 | 2.60 | 2.93 | 3.20 |
| GPU frame | 25.82 | 25.98 | 25.89 | 26.04 | 8.47 | 9.51 | 9.83 | 10.00 |
| fps, 1% low | 32.5, 30.5 | 33.2, 30.9 | 33.0, 30.8 | 33.3, 31.3 | 116.4, 78.4 | 106.3, 72.8 | 102.1, 63.7 | 99.7, 62.9 |

Fewer TLAS instances save Overgrown's frame thread 0.4 to 0.5 ms (the TLAS's instances and its recording), but the tour's moving camera builds bigger groups again: its pass costs up to 1.4 ms more and its 1% low drops 7 to 20%. The limit stays at 256. Tables: `/mnt/project-files/perf-results/r15-grouped-triangle-limit.md`.

### R16: motion history beside the ray traced scene (PI-18)

Fedora desktop, `d181d92e`, one release build, R9's scenes and window, `gi-high-hw.json`, pinned, without `AXCENITY_RAY_STEP_TIMES`; before is `AXCENITY_MOTION_BESIDE_RAYS=0`, alternating, three runs each, medians:

| | Overgrown spawn | Homestead tour |
|---|---|---|
| frame thread | 27.65 → **27.09** | 5.14 → 4.97 |
| Motion history | 1.92 → 0 | 0.24 → 0 |
| Ray traced scene (with motion history after) | 8.95 → 10.32 | 1.50 → 1.57 |
| GPU frame | 25.99 → 26.03 | 8.56 both |
| fps, 1% low | 32.99, 31.16 → **33.61, 31.25** | 115.0, 77.5 → 115.0, 77.7 |
| bound | CPU in one run of three → GPU in all | GPU |

The frame thread is 0.55 ms shorter in Overgrown Street (per run 27.65/27.49/27.65 → 27.26/26.99/27.09) and now just over its GPU frame, which holds every run; other sections moved under 0.04 ms. Only 0.55 of motion history's 1.92 ms overlaps: both jobs share most of their work out over the renderer's pool, so side by side they mostly take turns on the same threads. Tables: `/mnt/project-files/perf-results/r16-motion-beside-rays.md`.
