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

