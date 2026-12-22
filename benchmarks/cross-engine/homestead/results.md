# Desert Homestead: Axcenity against Unity HDRP and Unreal Engine 5, results

Measured 2026-11-25 on the owner's desktop: Ryzen 9 9950X3D, Radeon RX 9070 XT (16 GB), Fedora 45, kernel 7.3.4, Mesa 26.2.7 (RADV), GNOME on Wayland. What is compared and how: [README.md](README.md).

- **Axcenity**: `target/release/axcenity-player` built from main at a9370a3b with the working tree's changes, `benchmarks/features/owner-ultra.json` (Ultra, shadows Ultra to 300 studs, TAA, contact shadows, no ray tracing, no real-time GI).
- **Unity**: 6000.6.10f1 (Unity 6.6), HDRP 17.6.0, Vulkan, release Mono player, GPU Resident Drawer with GPU occlusion culling.
- Both pinned to CPUs 0-7 and 16-23, vsync off, a Wayland window, three runs of each (the median run is shown). Every run was limited by the GPU (99 to 100% load) unless a line says otherwise.

## In short

- **2026-12-22, four engines** (Godot 4.8 joins): at 2560 × 1440 Axcenity is level with or ahead of Unity in the porch, truck and windmill views and 1.07 to 1.21 times behind it in the others, ahead of Unreal in every still view, and 1.26 to 1.51 times behind Godot, which draws no clouds ("Four engines, 2026-12-22" below).
- **Unity HDRP draws this scene 1.2 to 1.7 times faster at 1920 × 1080 and 1.0 to 1.7 times faster at 2560 × 1405.** Five of the six views are between 1.3 and 1.7; the one with little sky in it (the porch) is 1.16 and 1.01.
- **Since then (2026-11-26) the clouds are done**: 0.04 to 0.30 ms with the same picture, and the gap is 1.1 to 1.4 times at 1920 × 1080 and 0.84 to 1.3 times at 2560 × 1405 ("After step 1" below). The rest of this section is as measured on 2026-11-25.
- **Then the scene pass (2026-11-26, later the same day)**: it lit most solid pixels before testing their depth. With the depth test first and the same picture, pixel for pixel, the six views are 186 to 246 frames a second at 1920 × 1080, 1.02 to 1.29 times behind Unity ("The plants' scene pass, profiled" below).
- **Then the draw order, foliage shadows through the leaves, and the thread (2026-11-26, third session)**: 200 to 254 frames a second at 1920 × 1080, 0.98 to 1.21 times behind Unity, with the one thing its picture had over the engine's (shadows that follow the leaves) now drawn ("Shadows through the holes, and the thread" below).
- **Then where a plant's shadow ends, and TAA in motion (2026-11-26, fourth session)**: shadows thin out over a band where they popped, and a moving picture stays a third sharper under TAA, for 3 to 6 frames a second (196 to 246 at 1920 × 1080, 1.01 to 1.23 times behind Unity). Cut-outs in the near cascades only was built and left off: most of their cost is in the near cascades ("Near cascades, where a plant's shadow ends, and TAA in motion" below).
- **Most of the gap is two things.** The engine's clouds cost 1.6 to 2.9 ms a frame at 1080p where the sky shows, against 0.3 ms for HDRP's. And the part of the engine's GPU frame that does not depend on the window's size is about 3.5 ms, against about 1.8 ms for HDRP's: at a quarter of the pixels the engine still needs 3.8 to 4.7 ms of GPU time a frame, which is what HDRP needs for the whole frame at full size (3.8 to 4.3 ms).
- **The frame's thread is the next limit.** It takes 4.0 to 5.0 ms (200 to 250 frames a second at most), 1.9 ms of it for the plants' 9,500 items. Unity's main thread takes 1.5 to 1.7 ms. With the clouds gone the windmill view is already limited by the thread, at 233 frames a second.
- **Axcenity is ahead on what it uses**: 1.1 to 2.1 cores' worth of CPU time against Unity's 3.6 to 6.8, 2.6 to 2.9 GB of video memory against 3.8 to 4.3 GB, volumetric fog at 0.38 ms against 0.88 ms, and it starts in 2.9 seconds against 4.2. It uses more memory (2.45 GB against 1.47 GB).
- **Unity cannot trace rays here.** Its player reports no ray tracing support with Vulkan under Linux, so only the rasterized configuration is compared. Axcenity's ray traced configurations run at 77 to 78 frames a second in the same views at 1080p.
- **2026-11-27, ray tracing in both**: HDRP traces rays only with DirectX 12, and Unity's Linux editor builds a Windows player without its ray tracing shaders, so Unity's numbers need the Windows editor (the port is ready for it). Axcenity with traced shadows and AO is 94 to 144 frames a second, over the 90 target in all six views. Rasterized, Unity is 1.08 to 1.38 times faster ("Ray tracing in both engines" below).
- **2026-11-28, Unreal Engine 5.9 joins** (the same dump, the same rules, timed the same way): at 1920 × 1080 Unreal is 0.71 to 1.03 times Axcenity's frame rate (170 to 195 frames a second, Axcenity 185 to 241, Unity 227 to 258); at 2560 × 1405 it is 0.79 to 1.27 times (161 to 183, in a window GNOME left at 2560 × 1440), ahead of both in the hero and mailbox views and the tour. Its frame barely grows with the window (5.1 → 5.6 ms in the hero view, Axcenity's 5.2 → 6.8), and it uses 1.1 to 1.5 cores and 2.3 to 2.5 GB of video memory ("Unreal Engine 5 beside the two" below).
- **2026-11-29, every engine at its full size** (benchmark requests R1 to R3): the Unreal port above rendered below the window's size. Unreal 5.9's `r.ScreenPercentage.Default.Desktop.Mode` defaults to scaling by the display's rows (100% at 720, about 75% at 1080, 62% at 1440 and 50% at 2160), so every Unreal number at 1080p, 1405p and 1440p before this date is of a smaller picture. With the port set to 100% (now its `DefaultEngine.ini`) and every engine's picture exactly the asked size, Axcenity is ahead of Unreal in every view at every size, ahead of Unity at 3840 × 2160 and in the lighter 1440p views, and behind Unity in the hero, mailbox and crane views at 1440p (Unity 1.11 to 1.15 times faster) and everywhere at 720p, where its frame's thread limits it ("Every engine at its full size" below).
- **The pictures are close** (`~/Projects/Unity Projects/Desert Homestead HDRP/Comparison/all-views.jpg`; with Unreal, `~/Projects/Unreal Projects/Desert Homestead UE/Comparison/all-views.jpg`): the same framing, plants, terrain paint and lighting direction in all six views. What differs is listed under "Appearance".

## Four engines, 2026-12-22

Axcenity, Unity HDRP, Unreal Engine 5.9 and Godot 4.8 on the same machine, the same day, the same scene: the 2026-12-22 dump of Desert Homestead (`Dump-2026-12-22`, with the owner's pier and pot fixes of 2026-12-21; 116,051 drawn items, 65,494 placed instances), the six still views and the 61-second tour, three runs of each, the engines taking turns, pinned to CPUs 0-7 and 16-23, vsync off. Each engine drew on its own headless mutter with a virtual monitor sized so its picture was exactly the asked size (`run.py --mutter`); every run's picture was 1920 × 1080 or 2560 × 1440 exactly. Pictures of the six views in the four engines: `~/Projects/Axcenity Projects/_compare-2026-12-22/stills/` (2560 × 1440) and `stills-1920x1080/`, a 2 × 2 grid a view.

- **Machine**: Ryzen 9 9950X3D (CPU governor `performance`), Radeon RX 9070 XT (RADV, Mesa 26.3.2, the card's power level `auto`: 3.1 GHz under load), 60 GB, Fedora 45, kernel 7.3.9, GNOME 51.2. Nothing else ran but an idle virtual machine (qemu, under 1% of a core).
- **Axcenity**: `target/release/axcenity-player` from main fad0bd3a4 (PR 979) on the branch with this harness, `benchmarks/features/owner-ultra.json`, cooked project copies.
- **Unity**: 6000.6.10f1, HDRP 17.6, Vulkan, release Mono player (no IL2CPP Linux module installed), GPU Resident Drawer with GPU occlusion culling.
- **Unreal**: 5.9.0 preview 2 (CL 60738873), Linux Shipping package, deferred, Lumen off, screen-space reflections, cascaded shadow maps, TAA, 100% screen percentage.
- **Godot**: 4.8-stable (official), Forward+ on Vulkan, release export template, mailbox present mode (uncapped; Godot's Wayland window here has no vsync-off mode), no volumetric clouds (Godot has none). The port is new ([README.md](README.md), "The Godot 4 port").
- Every engine's GPU was 93 to 100% busy: these are GPU-limited numbers.

**What each engine draws differs** (README.md): Godot draws no clouds (its saving), none of the ports sways the plants or draws the engine's sun rays, dust or water, and each draws its own sky, fog and shading. Godot's lead below is partly that it draws less: no cloud pass at all, against 0.04 to 0.36 ms for the engine's clouds at 1080p.

### Frame rate, 1920 × 1080

Frames a second, the median run of three (1% low in brackets); "÷ Axcenity" above 1 means faster than Axcenity.

| View | Axcenity FPS (1% low) | Unity FPS (1% low) | Unreal FPS (1% low) | Godot FPS (1% low) | Unity ÷ Axcenity | Unreal ÷ Axcenity | Godot ÷ Axcenity | Axcenity runs | Unity runs | Unreal runs | Godot runs | Drawn at |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hero | 190.4 (166) | 249.7 (222) | 167.2 (149) | 298.0 (220) | 1.31× | 0.88× | 1.56× | 181–192 | 249–250 | 164–169 | 297–304 | 1920×1080 |
| mailbox | 191.8 (154) | 249.0 (228) | 177.0 (158) | 300.2 (277) | 1.30× | 0.92× | 1.57× | 192–195 | 248–249 | 176–178 | 300–302 | 1920×1080 |
| porch | 210.4 (149) | 248.8 (234) | 186.9 (163) | 303.9 (294) | 1.18× | 0.89× | 1.44× | 209–211 | 248–250 | 186–189 | 302–305 | 1920×1080 |
| truck | 194.1 (115) | 240.5 (233) | 159.8 (143) | 314.0 (301) | 1.24× | 0.82× | 1.62× | 194–196 | 238–242 | 160–161 | 312–315 | 1920×1080 |
| windmill | 224.0 (172) | 266.8 (252) | 147.3 (131) | 385.7 (373) | 1.19× | 0.66× | 1.72× | 223–231 | 258–267 | 146–149 | 369–388 | 1920×1080 |
| crane | 182.0 (150) | 260.2 (247) | 164.4 (147) | 267.2 (258) | 1.43× | 0.90× | 1.47× | 177–183 | 252–262 | 160–165 | 267–268 | 1920×1080 |
| tour | 168.9 (84) | 220.5 (27) | 169.6 (138) | 298.2 (104) | 1.31× | 1.00× | 1.77× | 169–170 | 216–229 | 169–170 | 286–300 | 1920×1080 |

### Frame rate, 2560 × 1440

| View | Axcenity FPS (1% low) | Unity FPS (1% low) | Unreal FPS (1% low) | Godot FPS (1% low) | Unity ÷ Axcenity | Unreal ÷ Axcenity | Godot ÷ Axcenity | Axcenity runs | Unity runs | Unreal runs | Godot runs | Drawn at |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hero | 147.4 (129) | 161.6 (155) | 135.6 (123) | 214.5 (211) | 1.10× | 0.92× | 1.45× | 147–147 | 160–162 | 135–136 | 214–215 | 2560×1440 |
| mailbox | 150.0 (133) | 161.1 (148) | 146.1 (128) | 210.4 (204) | 1.07× | 0.97× | 1.40× | 150–150 | 160–162 | 146–146 | 210–211 | 2560×1440 |
| porch | 169.9 (140) | 165.2 (157) | 152.7 (138) | 214.4 (208) | 0.97× | 0.90× | 1.26× | 169–171 | 165–166 | 152–153 | 214–215 | 2560×1440 |
| truck | 159.7 (114) | 159.8 (145) | 130.9 (120) | 227.4 (224) | 1.00× | 0.82× | 1.42× | 160–160 | 158–160 | 131–131 | 227–227 | 2560×1440 |
| windmill | 200.6 (150) | 174.4 (168) | 123.6 (113) | 289.0 (284) | 0.87× | 0.62× | 1.44× | 200–201 | 174–175 | 123–124 | 289–289 | 2560×1440 |
| crane | 138.6 (124) | 168.2 (162) | 129.2 (119) | 189.6 (187) | 1.21× | 0.93× | 1.37× | 138–139 | 168–168 | 129–129 | 189–190 | 2560×1440 |
| tour | 141.3 (84) | 153.6 (28) | 136.6 (114) | 213.9 (92) | 1.09× | 0.97× | 1.51× | 140–141 | 147–154 | 136–137 | 213–214 | 2560×1440 |

### The tour, shot by shot

1920 × 1080 (leaving out the first second and the half second after each cut):

| Shot | Axcenity | Unity | Unreal | Godot | Unity ÷ Axcenity | Unreal ÷ Axcenity | Godot ÷ Axcenity |
|---|---|---|---|---|---|---|---|
| hero | 176.5 (140) | 247.3 (230) | 167.5 (149) | 294.6 (271) | 1.40× | 0.95× | 1.67× |
| mailbox | 165.5 (154) | 222.7 (140) | 170.4 (152) | 284.8 (273) | 1.35× | 1.03× | 1.72× |
| porch | 153.5 (83) | 228.1 (137) | 177.5 (157) | 288.5 (273) | 1.49× | 1.16× | 1.88× |
| truck | 155.0 (93) | 230.1 (202) | 159.4 (142) | 288.0 (219) | 1.49× | 1.03× | 1.86× |
| windmill | 213.2 (141) | 282.7 (176) | 186.8 (137) | 435.4 (300) | 1.33× | 0.88× | 2.04× |
| crane | 169.5 (144) | 253.4 (163) | 161.8 (145) | 283.6 (257) | 1.50× | 0.96× | 1.67× |

2560 × 1440:

| Shot | Axcenity | Unity | Unreal | Godot | Unity ÷ Axcenity | Unreal ÷ Axcenity | Godot ÷ Axcenity |
|---|---|---|---|---|---|---|---|
| hero | 141.2 (128) | 160.3 (155) | 135.1 (122) | 210.3 (196) | 1.14× | 0.96× | 1.49× |
| mailbox | 121.8 (113) | 151.7 (145) | 135.0 (122) | 197.3 (188) | 1.25× | 1.11× | 1.62× |
| porch | 140.8 (80) | 159.0 (152) | 146.7 (132) | 202.4 (194) | 1.13× | 1.04× | 1.44× |
| truck | 133.3 (93) | 152.3 (143) | 130.1 (118) | 209.6 (199) | 1.14× | 0.98× | 1.57× |
| windmill | 195.9 (141) | 183.0 (148) | 146.8 (112) | 313.9 (224) | 0.93× | 0.75× | 1.60× |
| crane | 135.6 (122) | 165.6 (148) | 129.6 (119) | 202.3 (180) | 1.22× | 0.96× | 1.49× |

### Time, memory and work, 1920 × 1080

| View | Engine | Frame ms | GPU ms | CPU ms (frame thread; Unity main + render; Unreal game + render + RHI; Godot render) | GPU load | GPU W | CPU cores used | Process VRAM MB | Process RAM MB | Triangles | Draw calls |
|---|---|---|---|---|---|---|---|---|---|---|---|
| hero | Axcenity | 5.25 | 5.11 | 4.34 | 100% | 297 | 2.4 | 2718 | 2932 | 9.0 M | 3208 |
| hero | Unity HDRP | 4.00 | 3.92 | 1.60 + 2.43 | 100% | 232 | 6.1 | 3849 | 1591 | 7.1 M | 15929 |
| hero | Unreal | 5.98 | 5.72 | 0.14 + 0.76 + 2.71 | 100% | 300 | 1.3 | 2459 | 1093 |  |  |
| hero | Godot | 3.36 | 3.28 | 1.30 | 100% | 302 | 1.5 | 1884 | 1595 | 6.5 M | 3910 |
| mailbox | Axcenity | 5.21 | 5.07 | 4.07 | 100% | 296 | 2.3 | 2694 | 2935 | 7.9 M | 2873 |
| mailbox | Unity HDRP | 4.02 | 3.94 | 1.56 + 2.53 | 100% | 281 | 5.3 | 3845 | 1579 | 6.1 M | 12927 |
| mailbox | Unreal | 5.65 | 5.39 | 0.14 + 0.75 + 2.63 | 100% | 266 | 1.4 | 2465 | 1097 |  |  |
| mailbox | Godot | 3.33 | 3.27 | 1.20 | 100% | 303 | 1.5 | 1884 | 1593 | 6.3 M | 3585 |
| porch | Axcenity | 4.75 | 4.53 | 4.36 | 98% | 286 | 2.6 | 2685 | 3008 | 8.5 M | 2922 |
| porch | Unity HDRP | 4.02 | 3.93 | 1.62 + 2.46 | 100% | 260 | 6.1 | 3847 | 1589 | 6.5 M | 15908 |
| porch | Unreal | 5.35 | 5.09 | 0.14 + 0.74 + 2.33 | 100% | 281 | 1.4 | 2460 | 1088 |  |  |
| porch | Godot | 3.29 | 3.24 | 1.22 | 100% | 303 | 1.5 | 1884 | 1592 | 6.5 M | 3779 |
| truck | Axcenity | 5.15 | 4.91 | 4.61 | 98% | 286 | 2.6 | 2736 | 2945 | 9.0 M | 3232 |
| truck | Unity HDRP | 4.16 | 4.08 | 1.68 + 2.54 | 100% | 259 | 6.4 | 3852 | 1593 | 6.6 M | 17755 |
| truck | Unreal | 6.26 | 6.01 | 0.14 + 0.78 + 2.79 | 100% | 288 | 1.3 | 2459 | 1117 |  |  |
| truck | Godot | 3.18 | 3.14 | 1.37 | 100% | 302 | 1.6 | 1884 | 1592 | 6.8 M | 4222 |
| windmill | Axcenity | 4.46 | 4.05 | 4.26 | 97% | 292 | 2.8 | 2699 | 2939 | 7.5 M | 2415 |
| windmill | Unity HDRP | 3.75 | 3.66 | 1.66 + 2.18 | 100% | 264 | 7.1 | 3850 | 1576 | 4.9 M | 17568 |
| windmill | Unreal | 6.79 | 6.50 | 0.14 + 0.79 + 3.71 | 100% | 284 | 1.1 | 2457 | 1101 |  |  |
| windmill | Godot | 2.59 | 2.55 | 1.17 | 100% | 300 | 1.7 | 1886 | 1592 | 5.2 M | 3480 |
| crane | Axcenity | 5.50 | 5.34 | 4.81 | 99% | 296 | 2.6 | 2726 | 2968 | 9.4 M | 3591 |
| crane | Unity HDRP | 3.84 | 3.77 | 1.62 + 2.26 | 100% | 270 | 6.7 | 3852 | 1589 | 6.4 M | 17123 |
| crane | Unreal | 6.08 | 5.86 | 0.14 + 0.78 + 2.66 | 100% | 302 | 1.3 | 2458 | 1096 |  |  |
| crane | Godot | 3.74 | 3.68 | 1.44 | 100% | 304 | 1.4 | 1884 | 1593 | 6.7 M | 4326 |
| tour | Axcenity | 5.92 | 5.33 | 5.42 | 93% | 263 | 2.4 | 3083 | 2988 | 8.4 M | 3103 |
| tour | Unity HDRP | 4.54 | 4.17 | 1.95 + 2.62 | 94% | 231 | 5.5 | 3876 | 1639 | 6.2 M | 15607 |
| tour | Unreal | 5.90 | 5.67 | 0.15 + 0.81 + 2.81 | 100% | 287 | 1.4 | 2465 | 1084 |  |  |
| tour | Godot | 3.35 | 3.24 | 1.26 | 98% | 295 | 1.5 | 1884 | 1596 | 6.1 M | 3678 |

### Time, memory and work, 2560 × 1440

| View | Engine | Frame ms | GPU ms | CPU ms (frame thread; Unity main + render; Unreal game + render + RHI; Godot render) | GPU load | GPU W | CPU cores used | Process VRAM MB | Process RAM MB | Triangles | Draw calls |
|---|---|---|---|---|---|---|---|---|---|---|---|
| hero | Axcenity | 6.78 | 6.63 | 4.34 | 100% | 299 | 1.9 | 3002 | 2948 | 9.0 M | 3208 |
| hero | Unity HDRP | 6.19 | 6.10 | 1.77 + 4.41 | 100% | 297 | 4.3 | 4288 | 1582 | 7.1 M | 15925 |
| hero | Unreal | 7.37 | 7.12 | 0.14 + 0.80 + 3.68 | 100% | 303 | 1.1 | 2740 | 1078 |  |  |
| hero | Godot | 4.66 | 4.60 | 1.33 | 100% | 304 | 1.1 | 2166 | 1592 | 6.5 M | 3910 |
| mailbox | Axcenity | 6.67 | 6.54 | 4.23 | 100% | 303 | 1.8 | 2972 | 2981 | 7.9 M | 2873 |
| mailbox | Unity HDRP | 6.21 | 6.10 | 1.71 + 4.55 | 100% | 297 | 3.7 | 4286 | 1578 | 6.1 M | 12927 |
| mailbox | Unreal | 6.84 | 6.60 | 0.14 + 0.76 + 3.53 | 100% | 303 | 1.2 | 2741 | 1079 |  |  |
| mailbox | Godot | 4.75 | 4.69 | 1.22 | 100% | 304 | 1.0 | 2166 | 1593 | 6.3 M | 3585 |
| porch | Axcenity | 5.88 | 5.73 | 4.40 | 100% | 298 | 2.2 | 2962 | 3025 | 8.5 M | 2922 |
| porch | Unity HDRP | 6.05 | 5.95 | 1.75 + 4.34 | 100% | 279 | 4.3 | 4287 | 1581 | 6.5 M | 15907 |
| porch | Unreal | 6.55 | 6.30 | 0.14 + 0.78 + 3.14 | 100% | 289 | 1.2 | 2742 | 1109 |  |  |
| porch | Godot | 4.66 | 4.58 | 1.24 | 100% | 303 | 1.1 | 2166 | 1594 | 6.5 M | 3779 |
| truck | Axcenity | 6.26 | 6.12 | 4.64 | 100% | 296 | 2.1 | 3018 | 2996 | 9.0 M | 3232 |
| truck | Unity HDRP | 6.26 | 6.17 | 1.84 + 4.42 | 100% | 284 | 4.5 | 4294 | 1594 | 6.6 M | 17752 |
| truck | Unreal | 7.64 | 7.40 | 0.14 + 0.82 + 3.72 | 100% | 301 | 1.1 | 2741 | 1084 |  |  |
| truck | Godot | 4.40 | 4.34 | 1.40 | 100% | 304 | 1.2 | 2166 | 1592 | 6.8 M | 4222 |
| windmill | Axcenity | 4.99 | 4.84 | 4.25 | 100% | 295 | 2.5 | 2939 | 2969 | 7.5 M | 2415 |
| windmill | Unity HDRP | 5.74 | 5.65 | 1.80 + 4.03 | 100% | 283 | 4.8 | 4293 | 1570 | 4.9 M | 17566 |
| windmill | Unreal | 8.09 | 7.86 | 0.14 + 0.80 + 5.00 | 100% | 303 | 0.9 | 2740 | 1096 |  |  |
| windmill | Godot | 3.46 | 3.40 | 1.21 | 100% | 304 | 1.4 | 2166 | 1590 | 5.2 M | 3480 |
| crane | Axcenity | 7.21 | 7.08 | 4.91 | 100% | 303 | 2.0 | 3007 | 3023 | 9.4 M | 3591 |
| crane | Unity HDRP | 5.95 | 5.86 | 1.77 + 4.17 | 100% | 290 | 4.6 | 4297 | 1587 | 6.4 M | 17117 |
| crane | Unreal | 7.74 | 7.50 | 0.14 + 0.83 + 3.60 | 100% | 304 | 1.1 | 2746 | 1079 |  |  |
| crane | Godot | 5.28 | 5.21 | 1.50 | 100% | 303 | 1.1 | 2166 | 1596 | 6.7 M | 4326 |
| tour | Axcenity | 7.08 | 6.72 | 5.41 | 97% | 297 | 2.1 | 3369 | 3008 | 8.4 M | 3103 |
| tour | Unity HDRP | 6.51 | 6.16 | 2.08 + 4.45 | 96% | 285 | 4.0 | 4330 | 1632 | 6.2 M | 15605 |
| tour | Unreal | 7.32 | 7.07 | 0.15 + 0.84 + 3.88 | 100% | 303 | 1.1 | 2748 | 1098 |  |  |
| tour | Godot | 4.67 | 4.56 | 1.30 | 99% | 301 | 1.1 | 2166 | 1596 | 6.1 M | 3678 |

GPU times are each engine's own (Axcenity's timestamp queries, Unity's FrameTimingManager, Unreal's `RHIGetGPUFrameCycles`, Godot's `viewport_get_measured_render_time_gpu`); triangles and draw calls are each engine's own counts and don't compare across engines (Unreal's Shipping build counts none). Unity's tour 1% low (27 at 1080p, 28 at 1440p) is its stalls at the shot cuts.

**Load**, median of the runs: Axcenity 1.45 s at 1080p and 1.34 s at 1440p from launch to the first frame (assets loaded); Unity 0.91 to 0.92 s and Godot 0.65 to 0.66 s to spawn the instances and place the camera (after the engine has started; not comparable with Axcenity's); Unreal 0.93 to 0.94 s from the process's start to the level's first frame.

### Axcenity's GPU time by pass, 1920 × 1080

| View | Shadows | Depth prepass | Ambient occlusion | Screen-space reflections | Volumetric fog | Clouds | Scene | Post-processing | UI | Camera reflection probe |
|---|---|---|---|---|---|---|---|---|---|---|
| hero | 1.15 | 0.59 | 0.13 | 0.06 | 0.39 | 0.29 | 2.26 | 0.17 | 0.01 | 0.06 |
| mailbox | 1.26 | 0.55 | 0.16 | 0.06 | 0.40 | 0.13 | 2.25 | 0.17 | 0.01 | 0.06 |
| porch | 1.49 | 0.55 | 0.21 | 0.05 | 0.41 | 0.04 | 1.53 | 0.17 | 0.01 | 0.06 |
| truck | 1.32 | 0.56 | 0.15 | 0.06 | 0.35 | 0.23 | 1.97 | 0.17 | 0.01 | 0.06 |
| windmill | 1.23 | 0.60 | 0.07 | 0.04 | 0.33 | 0.29 | 1.24 | 0.17 | 0.01 | 0.06 |
| crane | 1.08 | 0.61 | 0.13 | 0.05 | 0.40 | 0.25 | 2.55 | 0.17 | 0.01 | 0.07 |
| tour | 1.28 | 0.56 | 0.14 | 0.05 | 0.38 | 0.26 | 1.95 | 0.30 | 0.01 | 0.39 |

### What follows

- **At 1440p Axcenity is level with or ahead of Unity in three views** (porch 1.03×, truck 1.00×, windmill 1.15× Unity's rate) and behind it by 1.07 to 1.21 times in the others; at 1080p Unity is 1.18 to 1.43 times faster, where Axcenity's frame thread (4.1 to 4.8 ms) is close to its GPU time.
- **Axcenity is ahead of Unreal** in every still view at both sizes (Unreal 0.62 to 0.97 times Axcenity's rate) and level in the tour (1.00× at 1080p, 0.97× at 1440p).
- **Godot is the fastest of the four** (1.26 to 1.77 times Axcenity), on the least work: no clouds, simpler terrain and leaves, Godot's own lighter fog and SSAO.
- **Axcenity uses fewer CPU cores than Unity** (1.8 to 2.8 against 3.7 to 7.1) and less video memory than Unity (2.7 to 3.4 GB against 3.8 to 4.3), more than Unreal (2.5 to 2.7) and Godot (1.9 to 2.2).
- **Axcenity's 1% lows in the tour (84) are below Unreal's and Godot's**: frame-time spikes after the cuts, where new views load.

## Frame rate

Frames a second (1% low in brackets). "Unity ÷ Axcenity" above 1 means Unity is faster.

1920 × 1080:

| View | Axcenity | Unity HDRP | Unity ÷ Axcenity | Axcenity's three runs | Unity's three runs |
|---|---|---|---|---|---|
| hero | 139.9 (133) | 234.1 (215) | 1.67× | 138–140 | 233–236 |
| mailbox | 151.7 (141) | 232.6 (225) | 1.53× | 152–153 | 231–234 |
| porch | 203.7 (158) | 236.5 (203) | 1.16× | 203–205 | 234–236 |
| truck | 163.1 (142) | 226.7 (205) | 1.39× | 162–163 | 224–227 |
| windmill | 149.8 (138) | 256.8 (241) | 1.71× | 149–150 | 256–257 |
| crane | 150.5 (135) | 248.8 (211) | 1.65× | 150–154 | 248–250 |
| the tour, 61 seconds | 151.9 | 208.7 | 1.37× | 151–152 | 206–210 |

2560 × 1405 (what GNOME gives a window asked to be 2560 × 1440; Unity was told to draw the same size):

| View | Axcenity | Unity HDRP | Unity ÷ Axcenity | Axcenity's three runs | Unity's three runs |
|---|---|---|---|---|---|
| hero | 101.8 (96) | 163.4 (159) | 1.61× | 102–102 | 163–165 |
| mailbox | 114.8 (108) | 161.7 (159) | 1.41× | 115–115 | 161–163 |
| porch | 165.2 (144) | 166.1 (162) | 1.01× | 164–166 | 166–166 |
| truck | 123.0 (118) | 160.4 (157) | 1.30× | 123–125 | 160–161 |
| windmill | 106.9 (104) | 179.0 (175) | 1.67× | 107–107 | 179–179 |
| crane | 114.2 (111) | 172.7 (168) | 1.51× | 114–115 | 172–173 |
| the tour, 61 seconds | 112.4 | 150.9 | 1.34× | 112–113 | 151–154 |

The tour shot by shot, 1920 × 1080, leaving out the half second after each cut:

| Shot | Axcenity | Unity HDRP | Unity ÷ Axcenity |
|---|---|---|---|
| hero | 141.8 (111) | 232.1 (187) | 1.64× |
| mailbox | 143.7 (136) | 210.0 (141) | 1.46× |
| porch | 201.6 (171) | 219.5 (137) | 1.09× |
| truck | 152.0 (141) | 210.9 (129) | 1.39× |
| windmill | 157.1 (144) | 262.2 (136) | 1.67× |
| crane | 140.5 (127) | 234.3 (129) | 1.67× |

Within a shot the engine's frames are the more even: its 1% low is 78 to 95% of its average, Unity's 52 to 81%. The frames at the tour's five cuts are not compared. The engine's take 28 to 60 ms. Unity's take about 170 ms, and most of that is the port's own doing: it sets all 65,490 LODGroups again when the field of view changes, because the engine culls plants by distance and Unity by size on screen.

## What the machine was doing

1920 × 1080, the median run. CPU cores used is the process's CPU time over the wall time, all its threads.

| View | Engine | Frame ms | GPU ms | CPU ms | GPU W | CPU cores used | Video memory MB | Memory MB | Triangles a frame |
|---|---|---|---|---|---|---|---|---|---|
| hero | Axcenity | 7.15 | 7.05 | 4.30 (frame thread) | 302 | 1.5 | 2,632 | 2,443 | 10.3 M |
| hero | Unity HDRP | 4.27 | 4.15 | 1.55 (main thread) | 258 | 5.8 | 3,846 | 1,472 | 7.5 M |
| porch | Axcenity | 4.91 | 4.80 | 4.11 | 266 | 2.1 | 2,599 | 2,487 | 9.7 M |
| porch | Unity HDRP | 4.23 | 4.09 | 1.56 | 245 | 5.8 | 3,841 | 1,469 | 6.9 M |
| windmill | Axcenity | 6.67 | 6.56 | 4.12 | 300 | 1.7 | 2,576 | 2,483 | 8.6 M |
| windmill | Unity HDRP | 3.89 | 3.78 | 1.60 | 259 | 6.8 | 3,848 | 1,460 | 5.4 M |
| crane | Axcenity | 6.64 | 6.53 | 5.05 | 301 | 2.0 | 2,626 | 2,468 | 10.7 M |
| crane | Unity HDRP | 4.02 | 3.90 | 1.58 | 260 | 6.5 | 3,846 | 1,480 | 6.7 M |

- **The same geometry.** From the dump, the engine's own rules select 9,788 items and 3.61 M triangles in the hero view. The engine reports 10,050 items drawn, and 10.3 M triangles over its depth prepass, its scene pass and its four shadow cascades (8.0 M with shadows off). Unity reports 7.5 M over its passes: it has no full depth prepass.
- **Energy.** At the hero view the card draws 302 W for 140 frames a second in Axcenity (2.2 joules a frame) and 258 W for 234 in Unity (1.1).
- **Unity's CPU time** is spread over its job threads, which is where its 5 to 7 cores' worth goes. Its render thread's time (2.4 to 2.9 ms at this size) includes waiting for the GPU and is not shown.
- **Start-up**, from launch to the first frame with everything loaded: Axcenity 2.9 seconds, Unity 4.2 (0.85 of it spawning the instances, which a scene saved with them in it would not need).

The engine's GPU time by pass, ms, 1920 × 1080 and 2560 × 1405:

| View | Shadows | Depth prepass | Volumetric fog | Scene | Everything else | Scene at 2560 × 1405 |
|---|---|---|---|---|---|---|
| hero | 1.07 | 0.69 | 0.38 | 4.66 | 0.22 | 6.99 |
| mailbox | 1.14 | 0.63 | 0.39 | 4.05 | 0.25 | 5.83 |
| porch | 1.36 | 0.64 | 0.40 | 2.09 | 0.28 | 2.94 |
| truck | 1.12 | 0.67 | 0.34 | 3.63 | 0.23 | 5.33 |
| windmill | 0.80 | 0.73 | 0.32 | 4.46 | 0.22 | 6.92 |
| crane | 0.95 | 0.77 | 0.39 | 4.17 | 0.23 | 5.94 |

The scene pass is two thirds of the frame wherever the sky shows, and half as long at the porch, where it mostly doesn't.

## What each feature costs

One feature off at a time (`ablate.sh`), hero view, 1920 × 1080, one run each. "Saved" is how much shorter the frame is without it.

| Off | Axcenity saved ms | Unity saved ms |
|---|---|---|
| Everything on | 7.14 ms a frame | 4.30 ms a frame |
| Clouds (Axcenity: a flat sheet in their place; Unity: none) | 1.36 | 0.30 |
| Sun shadows | 1.76 | 1.38 |
| Volumetric fog | 0.38 | 0.88 |
| Contact shadows | 0.37 | 0.05 |
| Anti-aliasing (TAA) | 0.28 | 0.12 |
| Ambient occlusion | 0.02 | 0.09 |
| Sun rays | 0.00 | not in the port |
| What is left with all six off | about 3.0 | about 1.5 |

The crane view gives the same order (clouds 0.99 against 0.26, shadows 1.64 against 1.14, fog 0.37 against 0.89).

## Experiments on the engine alone

Each is a copy of the standing-still project with one thing changed, or one graphics setting changed. 1920 × 1080, one run.

| Change | View | FPS | Frame ms | Scene ms | Depth prepass ms | Shadows ms | Frame thread ms |
|---|---|---|---|---|---|---|---|
| None | hero | 139.9 | 7.15 | 4.66 | 0.69 | 1.07 | 4.30 |
| None | windmill | 150.4 | 6.65 | 4.45 | 0.73 | 0.79 | 4.12 |
| None | porch | 204.6 | 4.89 | 2.10 | 0.63 | 1.35 | 4.13 |
| No clouds (`Cover` 0) | hero | 180.7 | 5.53 | 3.04 | 0.69 | 1.06 | 4.32 |
| No clouds | windmill | 232.8 (limited by the thread) | 4.30 | 1.57 | 0.75 | 0.80 | 4.16 |
| No clouds | porch | 209.2 | 4.78 | 1.96 | 0.64 | 1.36 | 4.13 |
| No wind | hero | 146.1 | 6.84 | 4.55 | 0.48 | 1.07 | 3.88 |
| No painted foliage | hero | 170.4 | 5.87 | 3.86 | 0.31 | 0.96 | 2.39 |
| No painted foliage | porch | 265.2 | 3.77 | 1.45 | 0.31 | 1.21 | 2.14 |
| A quarter of the pixels (render scale 50%) | hero | 209.8 | 4.77 | 2.41 | 0.55 | 1.05 | 4.33 |
| A quarter of the pixels | porch | 230.8 (limited by the thread) | 4.33 | 1.22 | 0.50 | 1.38 | 4.20 |
| A quarter of the pixels, flat clouds | hero | 222.0 (limited by the thread) | 4.50 | 1.88 | 0.55 | 1.06 | 4.37 |

What they say:

- **Clouds are 1.6 ms at the hero view and 2.9 ms at the windmill** (the sky march, and the cloud's shadow worked out from seven noise look-ups in every lit pixel and every fog cell). The windmill view goes from 150 to 233 frames a second without them and then waits on the frame's thread.
- **Wind is 0.3 ms of GPU time and 0.4 ms of the thread's** (the prepass draws the swaying plants' motion; `Motion history` goes from 0.45 to 0.07 ms). Unity's plants don't sway, so the fairest single number for the engine is the no-wind one: 146 against 234 at the hero view, still 1.6 times.
- **The plants are 1.3 ms of GPU time and 1.9 ms of the thread's**: 9,500 of the 10,050 items drawn.
- **About 3.5 ms of the engine's GPU frame doesn't depend on the window's size.** From the two sizes, the hero view costs 3.5 ms plus 1.75 ms a million pixels, and Unity's 1.8 ms plus 1.2. At the porch, with little sky, the engine's cost per pixel is the lower of the two (0.75 against 1.17 ms a million), and its fixed part is still 3.4 against 1.8. At a quarter of the pixels the scene pass still takes 1.2 to 1.9 ms and the prepass 0.5.
- **Without foliage and without clouds the hero view's scene pass would still be about 2.2 ms**: the terrain, the house, the truck, the mountains and the clear sky. What of that is the terrain's shader and what is geometry isn't known yet.

## Ray traced configurations (Axcenity only)

Unity's player reports `SystemInfo.supportsRayTracing` false on this machine, so HDRP's ray traced effects can't be run for comparison. Axcenity, 1920 × 1080, one run:

| Configuration | hero | crane | The owner's target |
|---|---|---|---|
| Ultra (`owner-ultra.json`) | 139.9 | 153.6 | 120 |
| Ultra with real-time GI (`owner-ultra-gi.json`) | 139.5 | 150.2 | 90 |
| Ray traced shadows and ambient occlusion (`owner-rt-shadows-ao.json`) | 78.3 | 78.4 | 90 |
| Ray traced reflections as well (`owner-rt-all.json`) | 76.8 | 77.8 | 60 (100 for this project) |

## Appearance

From the stills of the six views, side by side:

- **The same**: framing, every plant and object in its place, the terrain's paint (the track, the pale ground by the house, the soil under plants), the direction and length of shadows, the haze at the foot of the range, the overall brightness (mean within about 6% in the three views checked).
- **Foliage shadows.** As measured on 2026-11-25 the engine's rasterized shadows were each card's whole outline, so plants cast dark blocks, where HDRP's follow the leaves and read as lighter and more believable: the clearest quality difference in Unity's favour. Since 2026-11-26 the engine's follow the leaves too (below).
- **Clouds.** The engine's are wispy and torn, with more shape in them than HDRP's default cumulus. In the engine's favour, and what it pays 1.6 to 2.9 ms for.
- **Mountains.** Lit evenly in the engine. In Unity's pictures a cloud's shadow lies over the right half of the range. A difference in where the clouds are, not in what either engine can do.
- **Ground and plants.** Unity's are warmer and paler (its tone curve, and HDRP's leaf translucency). The engine's ground has more contrast.
- **Motion** can't be judged from stills: the engine's plants sway and Unity's don't.

## Where each is ahead

| | Ahead | By |
|---|---|---|
| Frame rate, rasterized Ultra | Unity | 1.2 to 1.7× at 1080p, 1.0 to 1.7× at 1405p |
| Clouds' cost | Unity | 0.3 against 1.4 to 2.9 ms |
| GPU time that doesn't depend on the size | Unity | about 1.8 against 3.5 ms |
| The frame's thread | Unity | 1.5 to 1.7 against 4.0 to 5.0 ms |
| Contact shadows, TAA | Unity | 0.05 and 0.12 against 0.37 and 0.28 ms |
| Memory | Unity | 1.47 against 2.45 GB |
| Foliage shadows' look | Unity on 2026-11-25; level since 2026-11-26 | both follow the cut-out |
| CPU time used | Axcenity | 1.1 to 2.1 against 3.6 to 6.8 cores |
| Video memory | Axcenity | 2.6 to 2.9 against 3.8 to 4.3 GB |
| Volumetric fog's cost | Axcenity | 0.38 against 0.88 ms |
| Evenness of frames in a shot | Axcenity | 1% low at 78 to 95% of the average against 52 to 81% |
| Start-up | Axcenity | 2.9 against 4.2 seconds |
| Hardware ray tracing under Linux | Axcenity | Unity has none here |
| Wind, cloud shapes | Axcenity | not in the port; the engine's own |

## Plan of action

In the order the measurements give, as revised after the owner's review (2026-11-25). Each step keeps the picture as it is (the owner's rule: no frame rate bought by drawing less), starts from a measurement that fails today, and is checked by running `run.py` again. The frame rates given as "expected" are estimates from taking things away. None of them is a target until the change itself is measured.

1. **Clouds, first: work them out once, not per pixel per frame. Done 2026-11-26, except their shadows: see "After step 1" below.** 1.6 to 2.9 ms of a 6.6 to 7.2 ms frame, and HDRP shows 0.3 ms is enough for the same job. The clearest measured gap. What was built differs from the first two points below where measuring said so: nothing is kept between frames (half size and the shapes' texture were enough, and it leaves nothing to trail), and where half size is not enough a pixel is worked out in full.
   - Trace the cloud layer into a target of its own at half size and keep it between frames, moved by the camera's turn and the wind (the way TAA keeps its history), then lay it into the sky. Ultra keeps its 64 and 6 steps; they are just not all paid for by every sky pixel every frame.
   - Read the cloud's shape from tiling noise textures baked from the same functions, in place of five to seven value-noise look-ups worked out by arithmetic at every step.
   - Draw the cloud's shadow into a small top-down texture once a frame and sample it in `light_surface` and in the fog, in place of `cloud_fill` in every lit pixel.
   - Accepted on pictures as well as time: before and after, side by side, of the clouds' edges (against the sky and against the horizon's silhouettes), their motion (a turning camera, a cut, the wind's drift: no trails, no swimming), their lighting (noon and a low sun), and their shadows on the ground held still and drifting (no shimmer, no crawl). The existing cloud tests' pictures stay within their tolerance.
   - Timed by a "Clouds" GPU timer of its own. From the no-clouds runs plus HDRP's 0.3 ms the windmill view would go from 150 to about 215 frames a second at 1080p and the hero view from 140 to about 170: an estimate to be replaced by the measurement.
2. **GPU timers by what is drawn: required before any work on the scene pass. The timers and their first table are done (2026-11-26): see "After step 2" below, which sets what follows. Its first two moves (the plants' per-triangle cost, the cut-outs' depth) are done too: "The plants' scene pass, profiled".** At a quarter of the pixels the scene pass and the prepass still take 1.7 to 2.4 ms together; HDRP's whole fixed cost, shadows included, is 1.8 ms. Today only the whole pass is timed, and the experiments above give its parts only by taking things away.
   - Timers inside the prepass and the scene pass by what is drawn (terrain, painted foliage, models, sky and clouds), in `--bench`'s table, read at each view at a quarter of the pixels, at 1920 × 1080 and at 2560 × 1405, so each part has a fixed cost and a per-pixel cost.
   - Nothing below is started before that table exists, since without it the work could go to the wrong part. Then, by what it shows: the terrain's shader (seven layers with anti-tiling and height blend in every pixel) if the terrain is the large part; drawing solid geometry once where the prepass is not needed for it; culling items hidden behind others from the prepass's depth before the scene and shadow passes draw them (Unity culls on the GPU and has no full prepass: 7.5 M triangles a frame against the engine's 10.3 M for the same 3.6 M in view).
3. **The frame's thread: a prototype of plants kept on the GPU, before any rewrite. Started 2026-11-26 (the motion history and the grouped draws' materials shared among threads, two per-frame costs that were not the plants' removed; the GPU candidate is not built): "Step 3, started" and "Shadows through the holes, and the thread".** 4.0 to 5.0 ms a frame is a ceiling of 200 to 250 frames a second. In the runs above the GPU was the limit at both sizes (its frame took longer than the thread's in every view but the porch at 1920 × 1080); with step 1 done the windmill view reaches the thread's ceiling, and steps 2 and 4 will bring the others to it. The plants' items are 1.9 ms of it: `Levels of detail`, `Materials`, `Uploads`, `Culling and batches` and `Motion history` are 2.2 ms together today, and the encoding of 3,500 draws another 0.9. Unity's main thread does the same scene in 1.5 ms, on 3.6 to 6.8 cores' worth of CPU time against the engine's 1.1 to 2.1.
   - Two candidates, measured against each other and against today's path at the same views. **Worker threads**: the plants' culling, level-of-detail choice and instance packing shared among the renderer's threads (some of the frame's planning is shared already, `renderer/parallel.rs`), which keeps every draw as it is. **On the GPU**: each foliage group's instances in a buffer that stays there, with what is in view, its level of detail and its cull distance chosen by a compute pass and drawn indirectly (`multi_draw_indexed_indirect_count`, which wgpu has on Vulkan and DirectX 12 as a native feature), so the thread's work is per group and not per plant.
   - Behind a switch, with today's path kept as the fallback (and for adapters without indirect counts).
   - Compared on: the thread's time, GPU time, the process's memory and the card's, and the picture (the same plants at the same levels of detail, the same cross-fades, sway, shadows and motion vectors).
   - The rewrite is decided from that comparison, not from Unity's number.
4. **Shadows, by measurement only: 1.05 to 1.38 ms whatever the window's size.** The same as HDRP's, so this is not where Unity is ahead, but it is a fifth of the frame. Measure the four cascades one by one first (as "Shadows on the patch, cascade by cascade" did). The far cascades change little from frame to frame and are the candidates for being kept; the engine uses over 1 GB less of the card's memory than HDRP here, so there is room to keep them. A kept cascade must still show the plants' sway where a texel of it can: that is part of what is measured. Nothing is changed without a cascade's measurement that says so.
5. **Cut-out shadows for foliage in the rasterized path: a matter of the picture, kept apart from the speed work. Done 2026-11-26 at the owner's asking, on in every cascade, its cost measured on its own: "Shadows through the holes, and the thread". The near cascades only was then built and measured, and is off: "Near cascades, where a plant's shadow ends, and TAA in motion".** The one place Unity's picture is plainly better. The shadow pass already has the pipeline (`fs_shadow_cut_out`, which hair cards cast through); leaf cards were left casting whole because through their holes the Shadows pass of 36,000 leaf cards went from 0.19 to 0.42 ms (`bench_cut_out_foliage_shadows`, `renderer/lighting.rs`). So this is a switch and a measurement in Homestead, not a new shader: solid casters' draws don't change. Its cost is measured on its own (shadow time with and without, view by view), not folded into step 4's numbers, and the shadow pass is not made dearer just to match the reference: if the cost is large it becomes a quality setting's choice, or cut-outs in the near cascades only, where they can be seen.
6. **Put off until the large items are done**: contact shadows (0.37 against 0.05 ms), TAA (0.28 against 0.12), and memory (2.45 against 1.47 GB: look for meshes' and textures' CPU copies kept after upload).
7. **Ray tracing is its own track**: 77 to 78 frames a second against a target of 90 for shadows and ambient occlusion, with nothing in Unity to compare against on this machine. Steps 1 to 3 help it too: its frames contain the same clouds, scene pass and thread work.

After steps 1 to 3, by these numbers, the hero view at 1080p would be a little over 4 ms of GPU time and about 2.5 ms on the thread: about where HDRP is. That is an estimate from taking things away, not a measurement of the changes.

## After step 1: the traced clouds (2026-11-26)

The sky's clouds are now worked out before the scene pass: their shapes read from a texture, at half size where sky shows, then pixel by pixel, afresh wherever the half-size texels disagree (`crates/render/src/renderer/cloud_trace.rs`, [docs/rendering/clouds.md](../../../docs/rendering/clouds.md#the-traced-clouds)). Nothing is kept from one frame to the next. Same machine, settings and method; Axcenity run again (three runs, the median shown), Unity's numbers are those of 2026-11-25 above.

| View | Axcenity before | Axcenity now | Unity | Unity ÷ Axcenity now | Axcenity before | Axcenity now | Unity | Unity ÷ Axcenity now |
|---|---|---|---|---|---|---|---|---|
| | 1920 × 1080 | | | | 2560 × 1405 | | | |
| hero | 139.9 | 164.2 | 234.1 | 1.43× | 101.8 | 128.3 | 163.4 | 1.27× |
| mailbox | 151.7 | 162.9 | 232.6 | 1.43× | 114.8 | 125.2 | 161.7 | 1.29× |
| porch | 203.7 | 202.1 | 236.5 | 1.17× | 165.2 | 164.0 | 166.1 | 1.01× |
| truck | 163.1 | 197.4 | 226.7 | 1.15× | 123.0 | 167.3 | 160.4 | 0.96× |
| windmill | 149.8 | 230.4 | 256.8 | 1.11× | 106.9 | 211.9 | 179.0 | 0.84× |
| crane | 150.5 | 172.6 | 248.8 | 1.44× | 114.2 | 137.1 | 172.7 | 1.26× |
| tour (61 s) | 151.9 | 181.4 | 208.7 | 1.15× | 112.4 | 147.2 | 150.9 | 1.03× |

The runs' ranges are within 1.5% of their medians. In the larger window the engine is now level with HDRP over the tour and ahead in two views. The windmill view at 1920 × 1080 is limited by the frame's thread (4.15 ms; the GPU's frame is 4.16 ms at 98% load), as step 3 expects.

GPU time, ms, 1920 × 1080:

| View | Scene pass before | Scene pass now | Clouds pass | Saved | GPU frame before | GPU frame now |
|---|---|---|---|---|---|---|
| hero | 4.66 | 3.32 | 0.30 | 1.04 | 7.05 | 6.01 |
| mailbox | 4.05 | 3.50 | 0.14 | 0.41 | 6.49 | 6.06 |
| porch | 2.09 | 2.10 | 0.04 | −0.05 | 4.80 | 4.86 |
| truck | 3.63 | 2.35 | 0.23 | 1.05 | 6.03 | 4.98 |
| windmill | 4.46 | 1.74 | 0.30 | 2.42 | 6.56 | 4.16 |
| crane | 4.17 | 3.09 | 0.26 | 0.82 | 6.53 | 5.71 |

The clouds pass is 0.04 to 0.30 ms, against HDRP's 0.30 (0.06 to 0.44 ms in the larger window). Drawing the shapes' texture again, when the camera has moved 1,200 studs through the clouds, costs 0.47 ms once (measured by drawing it every frame).

**The picture**, traced against the sky pass's own clouds (which `AXCENITY_NO_CLOUD_TRACE=1` still draws), stills at 1920 × 1080 with TAA settled over 24 frames, in `target/cross-engine/homestead/clouds/` (each `*-compare.jpg`: the sky pass's, the traced, their difference eight times over):

| View | Mean difference of a channel (of 255) | Pixels more than 4 apart | More than 8 apart | Mean brightness, before and now |
|---|---|---|---|---|
| hero | 0.040 | 0.10% | 0.003% | 120.42, 120.39 |
| mailbox | 0.006 | 0.007% | 0.001% | 111.95, 111.95 |
| windmill | 0.143 | 0.76% | 0.04% | 95.44, 95.37 |
| crane | 0.025 | 0.06% | 0.003% | 115.56, 115.54 |
| wide (the tour at 78 s) | 0.041 | 0.10% | 0.003% | 116.35, 116.32 |

- **Edges.** A silhouette in front of the sky is the sky pass's own, at full size: only the clouds behind it come from the trace. A cloud's own edge is where the half-size texels disagree, so it is worked out per pixel as before, from the same per-pixel offset.
- **Motion.** There is no history, so a turning camera, a cut or the wind's drift cannot leave a trail: every frame is the picture a still of that moment would be. Under TAA a still view changes from one settled frame to the next by 0.391 of a level with traced clouds and 0.389 with the sky pass's (`traced_clouds_flicker_no_more_than_the_sky_passs`). The shapes' texture moves in whole texels, so drawing it again changes nothing (`traced_clouds_dont_change_when_their_shapes_are_drawn_again`).
- **Lighting.** Noon in the stills above. A low sun (24° up, the view toward the horizon behind posts) is in the renderer's tests at 512 × 512: against a picture drawn at four times the size and brought down, the traced clouds' error is 0.73 of a level on Ultra and the sky pass's 0.70, and the worst 32-pixel square is 1.42 against 1.40 levels. The tour's dusk could not be shot still (the still tool does not run the time of day), so a low sun in Homestead itself is not shown.
- **Shadows.** The clouds' shadows on the ground are untouched: every lit pixel still works them out from the noise, as before, so they are the same and as steady as they were. That is also what is left of the clouds' cost in the scene pass (about 0.25 ms in the hero view, by the no-clouds run): the item shader has no texture binding free for the shapes' texture, so it needs another way in.
- **Two findings on the way.** At 2048² the shapes' texture made thin veils visibly different, so it is 4096² (32 MB). And reading between half-size texels everywhere, without the per-pixel step, made a busy horizon up to 10 levels too bright in the test view; with it the cloud pass costs 0.19 ms more in the hero view and matches.

What it costs elsewhere: three textures, 52 MB at 1920 × 1080 (the shapes' 32 MB, a half-size and a full-size target). The process's video memory as the system reports it rose by 221 to 262 MB in every view (2.80 to 2.89 GB at 1920 × 1080). The rise is nearly the same in every view and five times the textures' size, which is what one more block from the memory allocator would look like, but that was not checked. The frame's thread is unchanged (4.1 to 4.9 ms).

One caution on the 1% lows: the three-run tables were measured while other work ran on the machine, and their 1% lows at 1920 × 1080 are lower than a quiet rerun's (hero 147 to 156, porch 157 to 160 frames a second, against the porch's 156 to 158 with the sky pass's clouds). The averages agree within 1%.

## After step 2: GPU time by what is drawn (2026-11-26)

The depth prepass and the scene pass are now timed by what is drawn, with a stamp between draws wherever that changes (`DrawnPart` in `crates/render/src/renderer/gpu_timer.rs`; `--bench` prints the table, `"gpu_parts"` in its JSON). For that, solid items are sorted by distance band and then by part: items, items scattered over the terrain (its painted plants, stones and litter), then the terrain. The new order and the stamps change nothing that can be measured: over three runs at 1920 × 1080 the hero view is 164.2 frames a second before, 165.7 with the new order and no stamps, 164.0 with them; the porch 202.1, 204.1, 203.3; the windmill 230.4, 228.6, 229.6; and the scene pass is within 0.05 ms in each. The frame's thread reads 0.07 to 0.15 ms higher in all three views (4.30 to 4.45 ms in the hero view, with 39 more draw calls of 3,500: a mesh that is both scattered and placed no longer shares a batch), which may be a real cost of about 2%.

GPU time, ms, at 1920 × 1080 (one run, with sprites timed apart; the three-run table, in which sprites were still counted with see-through items, agrees within 0.03 ms. The parts of the scene pass add up to it within 0.05 ms; the prepass's remainder is the motion vectors' pass, 0.24 ms in the hero view):

| View | Prepass: items | Prepass: scattered | Prepass: terrain | Scene: items | Scene: scattered | Scene: terrain | Scene: cut-outs' depth | Scene: sky | Scene: sprites |
|---|---|---|---|---|---|---|---|---|---|
| hero | 0.22 | 0.20 | 0.03 | 0.87 | 0.93 | 0.90 | 0.14 | 0.02 | 0.34 |
| mailbox | 0.23 | 0.18 | 0.03 | 1.02 | 0.73 | 1.15 | 0.14 | 0.01 | 0.42 |
| porch | 0.23 | 0.17 | 0.03 | 1.29 | 0.54 | 0.06 | 0.14 | 0.00 | 0.00 |
| truck | 0.22 | 0.18 | 0.03 | 0.94 | 0.70 | 0.45 | 0.12 | 0.02 | 0.00 |
| windmill | 0.14 | 0.27 | 0.01 | 0.43 | 0.99 | 0.02 | 0.18 | 0.04 | 0.00 |
| crane | 0.19 | 0.25 | 0.04 | 0.69 | 1.19 | 0.93 | 0.14 | 0.01 | 0.06 |

Decals and see-through items are 0.00 to 0.02 ms everywhere.

**By resolution.** Each view once more at 960 × 540 and 2560 × 1405 (one run each), and a line fitted through the three sizes: what a part costs whatever the window's size (fixed, ms) and what it costs for each million pixels of window (ms). Hero view, with the range over the six views:

| | Fixed, hero | Per million pixels, hero | Fixed, all views | Per million pixels, all views |
|---|---|---|---|---|
| Shadows | 1.07 | 0.00 | 0.83 to 1.37 | 0.00 |
| Depth prepass (whole) | 0.51 | 0.09 | 0.44 to 0.64 | 0.04 to 0.10 |
| Volumetric fog | 0.38 | 0.00 | 0.33 to 0.40 | 0.00 |
| Clouds | 0.16 | 0.07 | 0.01 to 0.16 | 0.01 to 0.08 |
| Scene: scattered items | 0.82 | 0.07 | 0.51 to 0.93 | 0.02 to 0.14 |
| Scene: items | 0.47 | 0.19 | 0.20 to 0.47 | 0.11 to 0.46 |
| Scene: terrain | 0.14 | 0.35 | 0.02 to 0.24 | 0.00 to 0.39 |
| Scene: cut-outs' depth | 0.07 | 0.04 | 0.06 to 0.15 | 0.01 to 0.04 |
| Scene: sprites | 0.00 | 0.16 | 0.00 | 0.00 to 0.21 |
| Post-processing and ambient occlusion | 0.07 | 0.08 | 0.06 to 0.07 | 0.06 to 0.10 |
| **GPU frame** | **3.75** | **1.09** | **3.30 to 3.77** | **0.38 to 1.22** |

What the table says, largest first:

1. **The fixed 3.3 to 3.8 ms is geometry, and its largest single part is shadows.** Shadows are 0.8 to 1.4 ms and do not move with the window (step 4). The prepass is 0.44 to 0.64 ms. The scene pass's fixed part is 0.9 to 1.6 ms, and about half of that or more is the scattered items.
2. **The scattered items cost the scene pass 0.5 to 0.9 ms however few pixels they cover**, and the prepass 0.11 to 0.23 ms for the same triangles. A part that is four to six times dearer in the scene pass than in the prepass, and does not get cheaper with fewer pixels, is paying per triangle: either the scene's vertex work (sway, and what lighting needs carried to each corner) or the shading of triangles smaller than a pixel's neighbourhood. Which of the two is not yet known, and it decides what to do: the next measurement is the scene pass with the plants' pixels shaded flat.
3. **Their cut-outs' depth is drawn twice.** The scene pass draws the cut-out surfaces' depth before lighting them (0.12 to 0.18 ms), though the prepass has just drawn the same depth. The scene pass could test against the prepass's depth where it has one.
4. **The terrain is the dearest pixel**: 0.35 to 0.39 ms for each million pixels of window where the ground fills the lower half of the view (hero, mailbox, crane), 0.9 to 1.15 ms at 1920 × 1080. Its seven layers with anti-tiling and height blend are the candidate, as the plan guessed, but for three of six views, not as the frame's fixed cost.
5. **Items** (the house, the truck, the windmill) are 0.4 to 1.3 ms at 1920 × 1080 and largest on the porch, where the house fills the window (0.46 ms for each million pixels).
6. **The dust is 0.34 to 0.42 ms in the hero and mailbox views** (0.60 and 0.76 ms at 2560 × 1405), all of it by the pixel: two emitters' sprites drawn over each other. The Unity port has no dust, so in those two views, and in the tour's first two shots, the engine draws something Unity does not. "What differs" called this small; it is a tenth of the scene pass there. Taking its time off the engine's frame, those two views would be about 1.33 to 1.35 times apart at 1920 × 1080, not 1.43 (worked out, not run).
7. **The sky is 0.00 to 0.06 ms** now that its clouds are traced before it.

So step 2's next moves, in this order and each from its own failing measurement: find which per-triangle cost the scattered items pay in the scene pass; let the scene pass use the prepass's depth for cut-outs; then the terrain's shader. Occlusion culling is not what the table points to first: nothing here says hidden items are a large share, and that needs its own count (items drawn whose pixels all fail the depth test) before it is built.

## The plants' scene pass, profiled (2026-11-26)

"After step 2" left one question: why the same plants cost the scene pass four to six times what they cost the prepass, whatever the window's size. The owner's brief asked for three comparisons before anything was changed. All numbers are at 1920 × 1080 on the owner's Ultra, the engine pinned as before; the tables are three runs each, the median shown.

### What the three comparisons found

**1. What the vertex shader carries to each corner.** The scene pass's fragment shader reads all 13 values `vs_main` hands on (32 numbers a corner). The prepass's has use for 9 of them (22 numbers): not for the light an item gives off, the item's middle and half size (the leaves' canopy shading) or whether it hangs. That count is from reading the shaders; what the driver then drops was not dumped. To price that, a measuring switch draws the scattered items' pixels with part of the work left out (`AXCENITY_PLANT_PROBE`, `crates/render/src/renderer/probe.rs`; the picture is wrong while it is on):

| Scattered items in the scene pass, ms | Hero | Windmill |
|---|---|---|
| As drawn | 0.94 | 1.01 |
| `flat`: only the position carried, a pixel costs nothing | 0.18 | 0.27 |
| `carried`: all 13 values carried and read, nothing done with them | 0.24 | 0.33 |
| `surface`: the material's textures read, nothing lit | 0.22 | 0.31 |
| The prepass, the same triangles | 0.20 | 0.27 |

So the corners' own work and the rasterizer's are 0.18 to 0.27 ms, the prepass's cost exactly. Carrying everything is 0.06 ms. The textures are nothing that can be measured. **Lighting the pixels is 0.7 ms of the 0.94 to 1.01.** A leaner plant vertex would save at most 0.06 ms here: that is not where the time is, and it sets what the step 3 prototype should expect from a lean payload.

**2. Draw calls.** In the hero view the frame's 3,532 draw calls are 879 in the scene pass, 869 in the prepass, 169 for the cut-outs' depth, 70 for the motion vectors and 1,545 in the shadow views. The plants are 339 of the scene pass's batches (9,473 items: 28 to a draw) and the same 339 in the prepass, so the count is not what differs between the two passes. What does matter is what changes between one draw and the next: see "The order of the draws" below.

**3. The depth test against `discard`.** This is where the time was. The standard material's fragment shader, `fs_main`, can `discard` (a cut-out's holes, a fading item's dither), and it writes depth. A GPU cannot test depth before running such a shader, because it does not know yet whether the pixel will be there to write its depth: it runs the whole shader first and tests after. Cut-outs already had their own way round this (their depth drawn first, then lit where depth is equal). Everything else solid did not: the house, the truck, the mountains, the stones, every plant part without holes. Each of their pixels was lit, shadows and clouds and all, whether or not it ended up hidden, and it stayed 0.7 ms however small the window because the hidden ones were lit too.

### What was changed, with the picture the same

Three things are in, on by default, each with a switch that puts the old path back. With all three the six views' stills (1920 × 1080, TAA settled over 24 frames) are **the original's pixel for pixel: 0 of 2,073,600 pixels differ in each view** (`target/cross-engine/homestead/scene-depth/`: `original` and `default`).

- **Solid items that leave no pixel out are lit by a shader with no `discard`** (`fs_prefilled`, with the plain depth test and depth written as before; `PrefillPipelines::whole`). A solid item of the standard material with no cutoff, in a batch where nothing is fading, has nothing `fs_main` would discard, so the two shaders give the same pixels, and the GPU now tests depth before lighting. A batch with a fading item in it keeps `fs_main`. Off with `AXCENITY_NO_WHOLE_SOLIDS=1`.
- **The scene pass's depth starts from the prepass's**, one representable step farther, in place of the far plane (`crates/render/src/renderer/depth_start.rs`). The prepass has drawn the same solid items from the same corners, so what will show is still nearer than what is there and is drawn as before, and whatever is behind it fails the test before it is lit, in whatever order it comes. The step back is what keeps the picture exact: a surface's own pixel still passes the same "nearer than" test and writes its own depth, so a second surface at exactly that depth fails as it always did. Only where the two passes have one sample a pixel each and the prepass is drawn: not under MSAA, which draws as before. The terrain's position is now `@invariant` like the items', which this needs. Off with `AXCENITY_NO_DEPTH_START=1`.
- **The motion vectors' instances** are worked out on the renderer's threads and only for the plants the camera sees (step 3's first piece, below). Off with `AXCENITY_NO_MOTION_SHARING=1`.

| View | As it was | Now | Unity | Unity ÷ now | 1% low, was and now |
|---|---|---|---|---|---|
| hero | 164.8 | 186.5 | 234.1 | 1.26× | 148, 159 |
| mailbox | 161.4 | 191.3 | 232.6 | 1.22× | 146, 163 |
| porch | 202.0 | 232.0 | 236.5 | 1.02× | 158, 165 |
| truck | 198.3 | 219.5 | 226.7 | 1.03× | 155, 166 |
| windmill | 225.4 | 246.1 | 256.8 | 1.04× | 173, 182 |
| crane | 170.3 | 192.9 | 248.8 | 1.29× | 146, 157 |

"As it was" is this build with the three switches set, which draws the original's pictures exactly; the runs' ranges are within 1.1% of their medians (the windmill's "now" 242.5 to 247.2). Unity's column is 2026-11-25's.

GPU time, ms (the scene pass, then its parts):

| View | Scene pass, was | Now | Items | Scattered items | Terrain | Cut-outs' depth | GPU frame, was and now | Frame's thread, was and now |
|---|---|---|---|---|---|---|---|---|
| hero | 3.27 | 2.57 | 0.86 → 0.55 | 0.93 → 0.80 | 0.90 → 0.66 | 0.14 → 0.11 | 5.96, 5.25 | 4.41, 4.16 |
| mailbox | 3.52 | 2.58 | 1.01 → 0.59 | 0.70 → 0.59 | 1.15 → 0.77 | 0.14 → 0.10 | 6.10, 5.14 | 4.17, 3.85 |
| porch | 2.08 | 1.45 | 1.27 → 0.69 | 0.52 → 0.50 | 0.06 → 0.06 | 0.14 → 0.09 | 4.85, 4.20 | 4.23, 4.00 |
| truck | 2.30 | 1.83 | 0.95 → 0.55 | 0.66 → 0.62 | 0.46 → 0.46 | 0.12 → 0.10 | 4.93, 4.45 | 4.57, 4.25 |
| windmill | 1.72 | 1.38 | 0.43 → 0.35 | 1.01 → 0.74 | 0.02 → 0.02 | 0.18 → 0.16 | 4.13, 3.72 | 4.30, 3.92 |
| crane | 3.14 | 2.51 | 0.70 → 0.51 | 1.24 → 0.97 | 0.92 → 0.73 | 0.14 → 0.14 | 5.76, 5.09 | 5.11, 4.71 |

The process's video memory and memory are unchanged (2.79 to 2.92 GB and 2.49 GB in both). The depth start is one full-screen pass writing depth; its cost is inside the scene pass's numbers above.

**The duplicate cut-out depth is not gone.** The scene pass still draws the cut-outs' depth (0.09 to 0.16 ms now, since most of what it draws fails the test early). Dropping it means lighting cut-outs wherever their depth *equals* the prepass's, which was built and measured first: every solid item lit where depth is equal, no fill, no `discard` anywhere. It was the fastest (hero 207.8 frames a second, scene pass 1.98 ms) and it is not in, because it does not draw the same picture: where two surfaces land on exactly the same depth value, "equal" lets both through and the last drawn shows, where "nearer than" shows the first. That was 0.14 to 1.2% of the pixels of a still (far mountains and foliage, where one step of the depth buffer is a stud or more, and a few props with doubled faces). It cannot be mended by drawing in the opposite order, since the ties are also between triangles of one mesh.

### The order of the draws: built, measured, off until the owner has looked

The scattered items were still 0.60 ms where the depth-equal experiment had them at 0.35, with the same pixels lit. The difference turned out to be **changes of pipeline between small draws**. Solid items are sorted by distance band, part, then mesh, so a band's plants alternate between the pipelines of cut-outs, solid parts and fading ones mesh by mesh, several hundred times a frame. Sorted by pipeline before mesh within each band and part (`pipeline_rank` in `renderer/lighting.rs`), the same draws cost the GPU 0.25 to 0.5 ms less. The frame's thread gains little: its encoding is 0.04 to 0.08 ms shorter over three runs (a first single run had suggested 0.15), and the 110 to 140 more draw calls the order makes take most of that back:

| View | Now | With the pipeline order | Scattered items, ms | Scene pass, ms |
|---|---|---|---|---|
| hero | 186.5 | 205.4 | 0.80 → 0.38 | 2.57 → 2.11 |
| mailbox | 191.3 | 205.2 | 0.59 → 0.29 | 2.58 → 2.23 |
| porch | 232.0 | 240.5 | 0.50 → 0.26 | 1.45 → 1.19 |
| truck | 219.5 | 224.9 | 0.62 → 0.32 | 1.83 → 1.47 |
| windmill | 246.1 | 245.0 (the thread's limit) | 0.74 → 0.43 | 1.38 → 1.06 |
| crane | 192.9 | 206.1 | 0.97 → 0.51 | 2.51 → 2.00 |

It is **off unless `AXCENITY_PIPELINE_ORDER=1` is set**, because it does not pass the owner's rule as it stands: any change to the order solid items are drawn in changes which of two surfaces shows where both land on exactly the same depth value. Against the original's stills:

| View | Pixels that differ | More than 4 of 255 apart | More than 8 apart | Largest difference | Mean difference of a channel |
|---|---|---|---|---|---|
| hero | 744 (0.036%) | 0.012% | 0.006% | 51 | 0.0013 |
| mailbox | 369 (0.018%) | 0.006% | 0.003% | 43 | 0.0007 |
| porch | 64 (0.003%) | 0.001% | 0.001% | 39 | 0.0002 |
| truck | 158 (0.008%) | 0.002% | 0.001% | 38 | 0.0003 |
| windmill | 355 (0.017%) | 0.003% | 0.001% | 30 | 0.0003 |
| crane | 4,623 (0.22%) | 0.073% | 0.031% | 46 | 0.0074 |

They are single pixels scattered through distant foliage (`target/cross-engine/homestead/scene-depth/crane-pipeline-order-compare.png` and `hero-…`: the original, the new order, their difference eight times over; the stills are in `pipeline-order`). Neither picture is the more correct one there: the depth buffer cannot tell the two surfaces apart, and which shows was always decided by the order they happened to be drawn in. The sort by part that step 2 added moved the same kind of pixel. For scale: in each view compared both times the mean difference is smaller than the traced clouds' was (hero 0.0013 against 0.040, mailbox 0.0007 against 0.006, windmill 0.0003 against 0.143, crane 0.0074 against 0.025), but its single largest differences are larger and, in the hero view, more of its pixels are over 8 apart (0.006% against 0.003%). **The decision is the owner's**: with it on, Unity's frame rate is 0.98 to 1.21 times the engine's across the six views (1.02 to 1.29 without).

What would remove the question is a depth buffer that can tell far surfaces apart (reversed depth: the same 32 bits, spread evenly over distance). Then the two paths would agree, and so would "equal", which would let the cut-outs' second depth go as well. It touches every pass that reads depth, so it is its own piece of work, not part of this.

### Two things learned about measuring

- A split that looked free was not. Giving fading items batches of their own *in the draws' order* (to keep the picture exact) took the hero view from 3,532 to 5,534 draw calls, the plants' scene time from 1.04 to 1.63 ms and the thread from 4.37 to 5.20 ms: slower than doing nothing. A batch with a fading item now simply keeps the old shader.
- Per-draw counts are now in `--bench`'s counts (`prepass draws`, `motion draws`, `depth fill draws`, `scattered batches`, `scattered items`, `depth from prepass`).

## Step 3, started: the frame's thread (2026-11-26)

With the scene pass shorter, the thread is the limit in the windmill view (3.92 ms against the GPU's 3.72) and within 10% of the GPU's frame in the porch, truck and crane views; in the hero and mailbox views the GPU's frame is still a millisecond longer (5.25 against 4.16).

**Where the plants' thread time is** (hero view, the thread's sections with and without the painted foliage, from the earlier take-away run): levels of detail 0.25 against 0.02 ms, materials 0.55 against 0.32, uploads 0.42 against 0.39, culling and batches 0.50 against 0.20, motion history 0.46 against 0.02, instances written 0.10 against 0.01, recording 0.32 against 0.20, encoding 0.85 against 0.58. Two things in that were not expected: **uploads cost 0.4 ms a frame with nothing to upload and no plants**, and materials 0.32 ms for 577 items. Neither is the plants', and both are on the thread every frame.

**The worker-thread candidate, first piece: the motion history.** It was the largest section only the plants pay: one thread built a 150-byte motion instance for every swaying plant the frame knew of, including those only a shadow view reaches, which the motion pass can never draw (it draws where the prepass did, and the prepass draws what the camera sees). Now the renderer's threads share the work and only the camera's draws are kept (`History::moved`, `DrawPlan::in_view`). Same build, both paths, 1920 × 1080:

| View | Motion history, ms | Frame's thread, ms | Motion draws | Frames a second |
|---|---|---|---|---|
| hero | 0.49 → 0.21 | 4.40 → 4.12 | 70 → 65 | 186.1 → 188.5 (the GPU's limit) |
| truck | 0.56 → 0.24 | 4.61 → 4.25 | 75 → 57 | 210.9 → 219.2 |
| windmill | 0.58 → 0.24 | 4.29 → 3.95 | 92 → 69 | 225.9 → 245.6 |

The picture is unchanged (0 pixels differ in the six stills, with the two changes above). One trap on the way: putting the instances in mesh order by sorting them moved 150 bytes at every swap and cost more than the sharing saved (0.79 ms on one thread); their places are sorted now, and each instance is copied once.

**What the candidate has left**, by the sections above: the materials' loop over grouped draws (one thread, a hash look-up a draw), culling and batches (shared already; 0.3 ms of it is the plants'), levels of detail (shared; a lock an item), and the 0.4 ms of uploads that is not the plants' at all. At the motion history's rate these are worth perhaps 0.5 to 0.8 ms together: an estimate, not a measurement.

**The GPU candidate is not built.** What was checked for it in wgpu 30's source, so the next step starts from facts:

- `RenderPass::multi_draw_indexed_indirect_count` needs `Features::MULTI_DRAW_INDIRECT_COUNT` (DirectX 12, and Vulkan 1.2 or `VK_KHR_draw_indirect_count`); no device in the engine asks for it yet.
- A draw's first instance in an indirect buffer needs `Features::INDIRECT_FIRST_INSTANCE`. On DirectX 12, `@builtin(instance_index)` leaves the indirect buffer's first instance out unless `InstanceFlags::VALIDATION_INDIRECT_CALL` is on, which a release build turns off by default and which adds a validating pass over every indirect buffer. The engine draws with DirectX 12 on Windows, so a path that finds its instances from `instance_index` must either keep that validation on or hand each draw its offset another way.
- What it can save on the GPU is bounded by the probes above: the plants' corners and rasterizing are 0.18 to 0.27 ms a pass and carrying every value 0.06 ms. Its case is the thread's 1.5 ms, not the GPU's.
- What it must reproduce to draw the same picture: each plant's level of detail with its hysteresis and 30-frame cross-fade (state per plant, kept between frames), the fade near the cull distance, shadows to 35% of it, the sway in all four passes, and the batches' order, which decides the pixels at depth ties as the section above shows.

## Shadows through the holes, and the thread (2026-11-26, third session)

The owner's brief: the rasterized foliage shadows drawn as each card's whole outline, a shimmer he saw with ray traced shadows on, the two costs on the thread that are not the plants', the rest of the worker-thread candidate, and the draw order's decision. Same machine, settings and method; three runs a view, the median shown, the engine alone (Unity's column is 2026-11-25's).

### Foliage shadows follow the leaves

Not a regression from the scene pass's new shader: `plan_part` sent only hair cards through the shadow pass's cut-out pipeline, a cost decision of 2026-11-18 (step 5 of the plan). Every cut-out of the standard material goes through it now, and each shadow view draws its whole casters first and its cut-outs after, so the pipeline changes once a view and not mesh by mesh (worth 0.11 ms of the Shadows pass in the hero view, 0.12 at the windmill). `AXCENITY_NO_CUT_OUT_SHADOWS=1` casts whole cards as before.

The Shadows pass, ms, with the draw order below on in both columns:

| View | Whole cards | Through the holes | More | Frames a second, whole and through |
|---|---|---|---|---|
| hero | 1.06 | 1.19 | 0.13 | 206.0, 200.9 |
| mailbox | 1.14 | 1.30 | 0.16 | 206.7, 200.4 |
| porch | 1.37 | 1.51 | 0.14 | 249.4, 241.1 |
| truck | 1.12 | 1.29 | 0.17 | 241.7, 232.0 |
| windmill | 0.79 | 1.21 | 0.42 | 272.6, 254.2 |
| crane | 0.96 | 1.13 | 0.17 | 213.8, 206.4 |

It is the feature's price, paid in every cascade (the cut-out pipeline reads the texture and can `discard`, so depth is not tested first), and HDRP pays the same for the same thing. Reading the opacity map only where a material has one was tried and was worth 0.00 to 0.02 ms, so it is not in. If the windmill view's 0.42 ms is too much, the plan's other choices are still open: a quality setting, or the near cascades only.

**The picture** (`target/cross-engine/homestead/final/`: `as-before`, `shadows-only`, `default`, 1920 × 1080, TAA settled over 24 frames). The blocks under plants are gone and the plants themselves are lighter, since their own cards no longer shade them whole: 7 to 9% of the pixels change in the four views with open ground (hero, mailbox, windmill, crane), 1.2% at the truck, 0.1% at the porch; mean brightness rises by 0.8 to 2.7 levels in those four. Against a ray traced still of the hero view the rasterized shadows now have the same shape and weight (`target/cross-engine/homestead/shadows/`: `whole`, `cut-out`, `rt`). With the switch set the six stills are the earlier build's pixel for pixel.

### The shimmer with ray traced shadows: what was checked and what was found

The three causes the brief named:

1. **The ray traced scene only holds what the frame's views reach: true, and mended where it could show.** Items in groups (the painted plants) are passed over when no view reaches them, and the views are the camera's, the shadow maps' cascades and the lamps'. In the hero view 14,869 of the 42,357 items within the ray tracing distance are traced, and the count changes every frame of a turn. At the owner's settings the cascades reach as far as the rays, so nothing that shades the picture is missing: the six ray traced stills with the whole world traced differ from the usual ones only on plants a side effect touched (with 28,000 more candidates the bending budget ran out, and in five of the views 1,800 to 4,500 swaying plants were traced at rest). Where the maps are off or reach less far than the rays, a plant beside the screen cast no shadow into it until it was turned into view (`a_grouped_item_out_of_view_still_casts_its_ray_traced_shadow_into_it` failed). Such a frame now also keeps what the sun's view of the camera's view holds (`sun_reach`). The owner's ray traced stills are unchanged by it (0 pixels in five views, 8 pixels one level apart in the sixth).
2. **The cut-outs' alpha is read at level 0 already** (`textureSampleLevel` in `cut_out_covers`, ray_shadows.wgsl and ray_cut_outs.wgsl). Nothing to change.
3. **There is no history in the ray traced shadows.** They are traced afresh each frame, smoothed by two passes across and down, and TAA does the rest; nothing of theirs can trail or be rejected. Frame to frame the picture changes no more with them than with the shadow maps: 0.56 against 0.58 levels over the ground of the hero view standing still in the wind, 5.25 against 5.48 turning at 3 degrees a second.

What did turn out to depend on the shadow maps with ray tracing on: **the light that comes through a leaf from behind** (`through_thin`, `soft_sun_visibility`) is always read from the cascades. With whole-card maps that put card-shaped patches on the plants themselves, 2.0 to 2.5% of the pixels of the hero, mailbox and crane views (0.5 to 1.0% more than 8 levels apart, up to 97), tied to the cascades' texels, which move with the camera. With the maps following the leaves those pixels are lit through the holes. Their frame-to-frame change standing still fell a little (0.89 to 0.64% of them more than 8 levels apart from one frame to the next).

**Not reproduced**: a shimmer that only ray traced shadows have. What the stills and sequences did show, in both modes, and what may be what was seen: (a) painted plants cast no shadow past 35% of their cull distance (`SHADOW_REACH`), so in the crane view most mid-distance grass and bushes have none, and as the camera moves each plant's shadow appears or goes at once; ray traced shadows are sharp enough to show it. It is a rule both engines were given (README, "What is the same"), so changing it is the owner's choice. (b) Under TAA a moving frame is 4 to 5 levels from the settled one over the ground in both modes: the picture softens in motion. Neither was changed.

### The draw order is the default

The owner's brief: if `hero-pipeline-order-compare.png` and `crane-pipeline-order-compare.png` show no structural z-fighting, make the order the default. They show single pixels scattered through far foliage and no bands or patches on any surface, so solid draws are now sorted by pipeline before mesh, and `AXCENITY_PIPELINE_ORDER=0` puts the old order back. With whole-card shadows this build's stills in the new order are last session's `pipeline-order` stills pixel for pixel; with the shadows through the holes the two orders differ by 63 to 4,626 pixels a view, as before.

### The thread: two costs that were not the plants', and one more shared loop

Each was found by timing inside the section, then mended with the picture unchanged (this build with `AXCENITY_PIPELINE_ORDER=0` and `AXCENITY_NO_CUT_OUT_SHADOWS=1` draws last session's stills: 0 of 2,073,600 pixels differ in each of the six views).

- **Uploads, 0.42 ms with nothing to upload.** 0.33 ms of it was one loop: 1,280 of the list's 1,659 own items are pieces of the two terrains, and each piece made its terrain's layers ready again every frame (the texture arrays looked up, the uniform of eight layers worked out and copied to the heap, 255 ns a piece). A terrain's layers are now made ready once a frame, by its first piece (`TerrainPass::prepare`).
- **Materials, 0.32 ms for 577 items.** The frame has 1,479 distinct materials, since each terrain piece is one, and a material's key is 480 bytes. Joining the threads' shares went through a map of the keys themselves, which hashed and moved each key and did it all again each time the map doubled: 0.23 ms. Sized up front it was 0.14 ms; found by a digest that the threads work out with the keys (`MaterialPlaces`), 0.06 ms.
- **The grouped draws' materials** (the plants' 14,800 draws, 0.25 ms on one thread) are worked out in parts on the renderer's threads and joined in order, so a material's place is still where the draws first come to it (the draw order follows it; `thousands_of_grouped_items_get_the_bindings_they_would_listed_one_by_one`). Worth about 0.05 ms: less than hoped, the joining being most of what is left.

The thread's sections, hero view, ms (last session's table, then this build):

| | Before | Now |
|---|---|---|
| Levels of detail | 0.24 | 0.24 |
| Materials | 0.54 | 0.33 |
| Uploads | 0.41 | 0.20 |
| Culling and batches | 0.58 | 0.62 |
| Motion history | 0.23 | 0.21 |
| Encoding | 0.88 | 0.83 |
| **The frame's thread** | **4.16** | **3.74** |

**Culling and batches is not done.** Timed inside, its 0.6 ms is the draws' keys 0.06 (shared), splitting solid from see-through 0.09 (one thread), the sort of 16,500 keys 0.27 (shared already), the culling and batching itself 0.13 (shared) and the joining 0.04. Sorting the draws' indexes by their keys, in place of the keys, was tried for the sort and the split and was worth 0.015 ms, inside the noise, so it is not in. The new draw order makes 100 to 140 more batches a view, which is the 0.02 to 0.05 ms this section rose by. Levels of detail were not touched (shared already; the time is a lock an item). What is left of the worker-thread candidate is small, by these numbers about 0.2 ms; the larger sums on the thread are now the recording and encoding of 3,650 draws (1.15 ms), which only fewer draws shortens.

### Where that leaves the six views

Frames a second (1% low), 1920 × 1080, Ultra:

| View | Last session | This build, old order and whole-card shadows | New order, whole-card shadows | Now (new order, shadows through the holes) | Unity | Unity ÷ now | GPU frame, was and now | Frame's thread, was and now |
|---|---|---|---|---|---|---|---|---|
| hero | 186.5 (159) | 189.6 (175) | 206.0 (183) | 200.9 (189) | 234.1 | 1.17× | 5.25, 4.89 | 4.16, 3.74 |
| mailbox | 191.3 (166) | 192.8 (178) | 206.7 (191) | 200.4 (184) | 232.6 | 1.16× | 5.14, 4.91 | 3.83, 3.56 |
| porch | 232.0 (142) | 235.5 (211) | 249.4 (223) | 241.1 (207) | 236.5 | 0.98× | 4.22, 4.06 | 3.96, 3.57 |
| truck | 219.5 (166) | 222.6 (195) | 241.7 (214) | 232.0 (209) | 226.7 | 0.98× | 4.46, 4.23 | 4.22, 3.79 |
| windmill | 246.1 (182) | 264.4 (232) | 272.6 (244) | 254.2 (222) | 256.8 | 1.01× | 3.72, 3.85 | 3.92, 3.53 |
| crane | 192.9 (156) | 195.2 (179) | 213.8 (195) | 206.4 (188) | 248.8 | 1.21× | 5.08, 4.75 | 4.71, 4.23 |

The runs' ranges are within 0.5% of their medians (last session's 1% lows were measured with other work on the machine and are low for that). Every run was limited by the GPU. Memory and video memory are unchanged (2.48 GB; 2.85 to 2.93 GB).

Ray traced shadows and ambient occlusion (`owner-rt-shadows-ao.json`, one run each, this build with the two switches set and without): hero 90.9 → 93.2 frames a second, crane 89.6 → 91.7 (the scene pass 2.32 → 1.90 and 2.29 → 1.82 ms by the draw order, the Shadows pass 0.13 and 0.18 ms dearer).

**Not run**: the larger window, the tour, Unity again, DirectX 12 or another card, the other crates' tests and the regression check (`axcenity-bench-check`).

## Near cascades, where a plant's shadow ends, and TAA in motion (2026-11-26, fourth session)

The owner's brief: keep the cut-out shadows to the near cascades to win back the windmill view's 0.42 ms, stop the plants' shadows popping at 35% of their cull distance, and find whether TAA or the shadows themselves are behind the distortion he sees round plant shadows while the camera moves. Same machine, settings and method; three runs a view, the median shown. `--bench` now times each of the sun's cascades (`Shadows: cascade 1` to `4` in `"gpu_parts"`).

### Cut-outs in the near cascades only: built, measured, left at every cascade

The windmill's 0.42 ms is not where the brief took it to be. By cascade (the windmill view, whole cards against through the holes, one run): the first cascade 0.14 → 0.29 ms, the second 0.18 → 0.31, the third 0.24 → 0.34, the fourth 0.22 → 0.25. So 0.28 of the 0.41 ms is in the two nearest cascades, where a plant covers the most texels and its holes are plainest, and those are the ones the brief keeps.

`ScenePipeline::cut_out_cascades` (`AXCENITY_CUT_OUT_CASCADES=0` to `4`) is how many of the nearest cascades cast through the holes; past them a cut-out casts whole, a hair card excepted. The Shadows pass, ms, and what the stills show against every cascade (1920 × 1080, TAA settled over 24 frames):

| View | Every cascade | Nearest three | Nearest two | Pixels that change with two | More than 16 of 255 apart |
|---|---|---|---|---|---|
| hero | 1.20 | 1.17 | 1.10 | 2.1% | 0.58% |
| mailbox | 1.30 | 1.27 | 1.21 | 1.1% | 0.27% |
| porch | 1.51 | 1.49 | 1.42 | 0.1% | 0.04% |
| truck | 1.30 | 1.26 | 1.18 | 0.5% | 0.19% |
| windmill | 1.22 | 1.19 | 1.08 | 1.6% | 0.33% |
| crane | 1.13 | 1.11 | 1.04 | 4.4% | 1.5% |

With two, the frame rate is 4 to 10 frames a second higher (windmill 252.9 → 263.2) and the picture loses what the third session added from 51 studs out: blocks under the mid-distance plants of the crane view, and the hero view's junipers shading themselves whole (`target/cross-engine/homestead/step2/crane-cascades-compare.png`, `hero-cascades-compare.png`). With three, 0.02 to 0.04 ms and 0.02 to 0.75% of pixels. The premise that the far cascades' texels are too coarse for a leaf's holes does not hold here: the tour's lenses are long (30° to 46°), so in the hero view the third cascade's texel is about 0.04 studs and the fourth's 0.10 (worked out from the cascades' sizes, not read back). **It is left at every cascade**, which draws the third session's stills pixel for pixel; two is one constant away if the owner wants the 0.1 ms more than the mid-distance shadows.

### A plant's shadow thins out before it ends

Painted plants cast no shadow past 35% of their cull distance, all at once. Now the shadow is whole to 35% and thins to nothing at 45% (`ShadowReach` in `renderer/lod.rs`; [docs/rendering/shadows.md](../../../docs/rendering/shadows.md)): dithered in the shadow maps, ray by ray in ray traced shadows (an item without holes, whose hits a ray cannot pass over, still goes at once there, half way through the band).

**The pop, measured.** Two settled stills of the crane view with the line moved by 1% of the cull distance, which is what the camera moving that much nearer does to the shadows and to nothing else (`target/cross-engine/homestead/step3/crane-shadow-pop-compare.png`):

| | Pixels more than 8 levels apart | More than 16 | Largest change |
|---|---|---|---|
| Shadow maps, sudden end | 0.027% | 0.020% | 99 |
| Shadow maps, thinning | 0.003% | 0.000% | 25 |
| Ray traced, sudden end | 0.027% | 0.016% | 95 |
| Ray traced, thinning | 0.001% | 0.000% | 29 |

**What reach costs** (the Shadows pass against 35% with a sudden end, one run a view): to 50% with no fade 0.10 to 0.13 ms; to 70% 0.22 to 0.27 ms in five views, and in the crane view the frame plans over 12,000 casters there, so its far cascades start taking turns; whole to 25% thinning to 35%, 0.00 to 0.04 ms (and less shadow than before); whole to 30% thinning to 40%, 0.03 to 0.06 ms; whole to 35% thinning to 45%, 0.08 to 0.12 ms. The last is in, since it takes no shadow away that was there. The Unity port still ends its shadows at 35% (README, "What differs").

### TAA in motion: what was measured

Sequences of 90 moving frames and 50 held, with the wind stopped so only the camera moves: a sideways walk of 0.2 studs a frame and a turn of 0.4° a frame, from the hero and the crane views (`target/cross-engine/homestead/step3/motion/`). "Apart" is the last moving frame against the settled frame of the same view, in levels of 255 (mean; the share of pixels more than 8 apart).

| Drawn with | hero, walk | hero, turn | crane, walk | crane, turn | Still, frame to frame |
|---|---|---|---|---|---|
| Shadow maps, no anti-aliasing | 0.01 | 0.00 | 0.00 | 0.00 | 0.001 |
| Ray traced shadows, no anti-aliasing | 0.01 | 0.00 | 0.00 | 0.00 | 0.001 |
| Shadow maps, TAA as it was | 2.01 (5.6%) | 3.57 (12.9%) | 1.94 (5.0%) | 3.62 (12.7%) | 0.30 to 0.57 |
| Ray traced shadows, TAA as it was | 1.90 (5.1%) | 3.34 (11.8%) | 1.87 (4.6%) | 3.32 (11.0%) | 0.29 to 0.54 |
| Ray traced, history read through the spline | 1.56 (3.8%) | 2.26 (6.0%) | 1.44 (3.2%) | 2.27 (5.7%) | 0.29 to 0.54 |
| Ray traced, history held to one spread of the mean | 1.68 (4.2%) | 2.95 (9.5%) | 1.64 (3.6%) | 2.92 (8.7%) | 0.33 to 0.60 |
| Ray traced, each pixel's own motion | 1.95 (5.3%) | 3.34 (11.8%) | 1.90 (4.8%) | 3.31 (10.9%) | 0.29 to 0.54 |
| Ray traced, the spline and the spread together | 1.38 (3.2%) | 1.98 (4.6%) | 1.27 (2.6%) | 1.98 (4.4%) | 0.33 to 0.60 |
| Ray traced, this frame's share 0.2 | 1.56 (3.7%) | 2.56 (7.5%) | 1.57 (3.4%) | 2.58 (7.1%) | 0.58 to 1.11 |
| The editor's settings at 998 × 405, as it was | 1.99 (5.9%) | 3.58 (12.3%) | 1.97 (5.5%) | 3.64 (12.8%) | 0.35 to 0.61 |
| The editor's settings at 998 × 405, the spline | 1.70 (4.8%) | 2.44 (6.5%) | 1.57 (4.0%) | 2.51 (7.0%) | 0.35 to 0.61 |

What that says:

1. **The shadows are steady under a moving camera, both kinds.** Without anti-aliasing a moving frame is the settled frame, to a hundredth of a level. Nothing in the shadow maps or in the ray traced shadows trails, warps or lags when only the camera moves.
2. **All of what changes in motion is TAA, and it is the same with either kind of shadow.** It is a softening of the whole picture, the ground's texture and the plants' edges alike, not something round shadows (`hero-turn-taa-compare.png`, `crane-turn-taa-compare.png` in the motion folder).
3. **Its largest part was how last frame's picture was read.** Between pixels it was a plain blend of four, which blurs a little more each frame. Read through the spline that upscaling TAA already used, a turning frame is a third nearer the settled one, for 0.01 ms. This is in (`fs_taa`, [docs/rendering/temporal.md](../../../docs/rendering/temporal.md)); a still picture changes by one level in 1.3 to 1.5% of its pixels.
4. **Variance clipping helps a little and costs steadiness**: a tenth less softening, a tenth more flicker standing still. Not in. A larger share for this frame doubles the flicker. Taking a pixel's own motion changes nothing: the nearest surface's motion is not dragging the ground along.
5. **The editor's viewport and the player differ in size and pace, not in TAA.** One pipeline, the same eight jitter places, the same motion vectors. The editor's saved layout draws 998 × 405 pixels, so a blade of grass and its shadow are under a pixel wide sooner (a tenth more flicker standing still above); an editor nobody touches draws swaying scenery at 30 frames a second, where TAA's blend takes three times as long to follow a swaying shadow as at 90; and the owner's editor settings add real-time GI and ray traced reflections.
6. **Ray traced shadows of swaying plants are not left behind here.** In every sequence with the wind on, at both sizes, the ray traced scene bent every plant whose sway shows (470 to 3,500 a frame, none left out for the budget, none waiting for a build).

**Still not reproduced: a shimmer only ray traced shadows have.** What was found and mended is in both modes: the pop at the end of a plant's shadow, and the softening in motion. If something is left after these, the next things to look at are a swaying plant's shadow on still ground (the ground's motion is the camera's alone, so TAA holds the old shadow to the colors round the pixel and follows it over about ten frames) and the editor's 30 frames a second while idle.

### Where that leaves the six views

Frames a second (1% low), 1920 × 1080, Ultra. "As it was" is this build with `AXCENITY_SHADOW_REACH=0.35,0` and `AXCENITY_TAA_PROBE=soft`, which draws the third session's stills pixel for pixel (0 of 2,073,600 in each view).

| View | As it was | Now | Unity | Unity ÷ now | Shadows pass, was and now | Frame's thread, was and now |
|---|---|---|---|---|---|---|
| hero | 199.4 (188) | 196.1 (185) | 234.1 | 1.19× | 1.19, 1.27 | 3.71, 3.71 |
| mailbox | 198.6 (182) | 195.6 (183) | 232.6 | 1.19× | 1.30, 1.37 | 3.46, 3.51 |
| porch | 238.4 (207) | 233.3 (212) | 236.5 | 1.01× | 1.51, 1.62 | 3.56, 3.56 |
| truck | 229.3 (199) | 223.9 (201) | 226.7 | 1.01× | 1.30, 1.41 | 3.79, 3.82 |
| windmill | 251.6 (228) | 245.5 (221) | 256.8 | 1.05× | 1.22, 1.32 | 3.45, 3.56 |
| crane | 204.9 (186) | 201.6 (187) | 248.8 | 1.23× | 1.13, 1.22 | 4.17, 4.31 |

Ray traced shadows and ambient occlusion (`owner-rt-shadows-ao.json`), the same two builds:

| View | As it was | Now | Ray traced shadows pass, was and now | Frame's thread, was and now |
|---|---|---|---|---|
| hero | 92.7 (89) | 91.9 (88) | 2.18, 2.25 | 6.45, 6.42 |
| mailbox | 84.1 (80) | 84.5 (81) | 2.62, 2.54 | 6.22, 6.16 |
| porch | 109.3 (104) | 107.8 (103) | 2.15, 2.16 | 6.57, 6.61 |
| truck | 116.1 (109) | 116.8 (110) | 1.54, 1.48 | 6.71, 6.76 |
| windmill | 92.2 (88) | 90.8 (86) | 3.01, 3.03 | 6.71, 6.79 |
| crane | 90.9 (87) | 87.5 (84) | 2.15, 2.35 | 8.32, 8.60 |

The runs' ranges are within 1% of their medians, one run excepted (the hero's third "as it was", 194.8). Every run was limited by the GPU. All of the cost is the longer reach: 1,700 to 2,400 more caster draws a view. **The crane view with ray traced shadows goes under the owner's 90**, from 90.9 to 87.5: the price of the fade as built, and whole to 30% thinning to 40% would be about half of it.

**Not run**: the larger window, the tour, Unity again (its port still ends shadows at 35%), DirectX 12 or another card, the regression check (`axcenity-bench-check`). Tests run: `cargo test -p axcenity-render` (507 passed), the `ui` and `core` crates' library tests, `cargo clippy --workspace --all-targets -- -D warnings`.

## The idle editor, a swaying shadow on still ground, and the camera changing pace (2026-11-26, fifth session)

The owner's brief: check how the editor's 30 frames a second while idle meets camera movement, wind and every ray traced effect at once (ray traced shadows, ambient occlusion, reflections, real-time GI) at the editor's 998 × 405; make sure input wakes it without a late frame, which would show as a jump in what TAA has gathered; and find whether swaying plants' shadows on still ground trail or warp while standing in the wind, before changing any filter. Same machine. Pictures are from the still tool at the editor's saved graphics settings (`target/cross-engine/homestead/step5/graphics/editor.json`), 998 × 405; the editor itself was timed in its debug build (the one the owner runs) on a copy of the project with scratch settings.

### The editor has no 30 frames a second to wake from

`AXCENITY_WAKE_LOG=3` (new; [docs/benchmarks.md](../../../docs/benchmarks.md)) prints every frame of an untouched editor, how long after the last it came and which lines of code asked for it, and every three seconds wakes the editor as an input event would.

| The project copy | Frames while nobody touches it | Asked for by | A woken frame, after it was asked for |
|---|---|---|---|
| As it is | 18.4 ms apart (54 a second; 1 in 100 over 20.4, the longest 24.5, of 2,056) | the particles, every frame (`viewport.rs`, "Particles keep moving"), and the scenery's timer | median 6.8 ms, at most 18.0 |
| Its two dust emitters removed | 18.3 ms apart (the longest 22.5 of 2,605) | the scenery's timer alone | median 4.6 ms, at most 14.8 |
| And the wind stopped | 15.9 ms apart | the scenery's timer (the clouds drift) | 0.0 to 13.8 ms |

1. **The pace meant to be 30 a second is 55 to 60.** `viewport::shader_time` asks for the next frame a thirtieth of a second on; egui takes its guess at a frame's length, a sixtieth, off every such wait (`Context::request_repaint_after`), so the frame comes 16.7 ms after it was asked for. In the debug editor Desert Homestead with every ray traced effect draws in 18.3 ms, so the editor simply draws as fast as it can, touched or not.
2. **Particles ask for every frame**, so a project with an emitter in view never had the slower pace even in intent.
3. **Input is taken by the next frame.** A woken frame came a median 5 to 7 ms after it was asked for and never more than one frame; the frame it woke was as long as any other (18.0 to 20.8 ms). eframe replaces a pending timed repaint with one now when a window event arrives (`handle_event_result`), and `keep_frames_steady` counts any event, a held key or a held button as input. A view cube swing and a held fly key ask for the next frame themselves. Nothing here arrives a frame or two late.
4. **Were the pace really 30, the picture would not jump on waking.** Two sequences, standing still in the wind at a thirtieth and at a ninetieth of a second a frame and then turning at a ninetieth, with the same clock, camera and jitter from the first moving frame on, are 0.80 levels apart before the turn and 0.84 at its first frame (the clouds, which gather over frames, are all of it).

Not changed: the pace itself. Making it a real 30 would spare the GPU as the code means to, and coarsen the sway of an untouched editor; it is in [the wiki's limitations](../../../wiki/Roadmap/Known-Limitations.md) for the owner to decide.

### A swaying shadow on still ground does not trail

Standing still for 150 frames with the wind on, then the clock stopped for 50: the last windy frame against the settled picture of the same moment, in levels of 255 (mean; the share of pixels more than 8 apart). "Floor" is two settled frames against each other, which TAA's jitter alone makes differ. "Ground" is the pixels no plant ever covers (from a sequence drawn without shadows or anti-aliasing), so only light and shadow can change there.

| Drawn with | View | Whole picture, 30 a second | 90 a second | Floor | Ground, 30 a second | 90 a second | Floor |
|---|---|---|---|---|---|---|---|
| Every ray traced effect, no anti-aliasing | all three | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 |
| Every ray traced effect, TAA | hero | 1.14 (1.2%) | 0.99 (0.9%) | 0.81 (0.4%) | 1.02 (0.50%) | 1.00 (0.49%) | 0.91 (0.28%) |
| | crane | 1.16 (1.0%) | 1.08 (0.9%) | 0.87 (0.3%) | 0.86 (0.27%) | 0.86 (0.26%) | 0.81 (0.14%) |
| | a bush from 10 studs | 1.15 (0.9%) | 1.09 (0.8%) | 0.95 (0.3%) | 0.97 (0.04%) | 0.96 (0.04%) | 0.91 (0.03%) |
| Shadow maps, TAA | hero | 1.19 (1.5%) | 1.03 (1.2%) | 0.84 (0.4%) | 1.05 (0.73%) | 1.03 (0.71%) | 0.94 (0.34%) |
| | crane | 1.22 (1.3%) | 1.13 (1.2%) | 0.91 (0.3%) | 0.92 (0.55%) | 0.91 (0.53%) | 0.84 (0.18%) |
| | a bush from 10 studs | 1.20 (1.3%) | 1.13 (1.0%) | 0.98 (0.4%) | 0.99 (0.17%) | 0.98 (0.13%) | 0.93 (0.05%) |
| Every ray traced effect, TAA, four times the wind | a bush from 10 studs | | | | 1.05 (0.22%) | 1.00 (0.09%) | 0.91 (0.03%) |
| Shadow maps, TAA, four times the wind | a bush from 10 studs | | | | 1.07 (0.38%) | 1.01 (0.23%) | 0.92 (0.04%) |

1. **Nothing in the ray traced effects keeps anything from one frame to the next.** Without anti-aliasing a windy frame is the settled picture of its moment to one level, with ray traced shadows, ambient occlusion, reflections and GI all on. There is no filter over time in them to trail (the fog's and the clouds' gathering apart); what follows the wind late can only be TAA.
2. **On the ground TAA is within a tenth of a level of its own floor**, at either pace, and the ray traced picture is nearer its floor than the shadow maps' is. Two to three in a thousand ground pixels are more than 8 levels off for the wind's sake, and they sit round the plants' feet and thin stems, not in the shadows (`step5/editor-hero-30-where.png`, `bush-w4-worst-ground.png`).
3. **Only at four times the wind does the pace show**: 0.22% of ground pixels at 30 a second against 0.09% at 90, none over 41 levels. That is TAA following a shadow edge over its ten frames, and too little to see.
4. The settings' real-time GI changed no pixel of these views, and ray traced reflections 0.2% of them by at most 6 levels: the picture is its shadows and ambient occlusion.

So no change to any filter for this. The warping the owner sees round plant shadows is not the shadows trailing while he stands still.

### The camera changing pace threw TAA's history away: mended

Found while measuring the wake. TAA drops a pixel's history where its motion differs from last frame's by more than two pixels, meant for what a moving part uncovers. A camera that starts to turn, stops, or turns by a different amount each frame changes every pixel's motion at once, so the whole picture started again from one frame as drawn: no anti-aliasing, and every per-pixel noise bare (ray traced shadows' and ambient occlusion's lean on TAA most). The sequences of the fourth session turned by exactly the same amount every frame, which is the one motion that never showed it.

Sharpness of each frame (the mean size of the Laplacian below the sky; the settled picture reads 20, the picture without anti-aliasing 26.5), the bush view turning 0.4° a frame, every ray traced effect on:

| Sequence | As it was | Now |
|---|---|---|
| A steady turn | 11.5 to 11.9 every frame | the same (within 0.02 levels a pixel) |
| The first frames of a turn, from standing still | 26.8, 20.5, 17.8, 16.3, 15.0 … 11.7 after twenty | 16.8, 15.6, 14.4, 13.9, 13.4 … 11.7 |
| One frame three times as long, in a steady turn | 27.4, 27.4, 20.6, 18.0, 16.1 … fourteen frames to settle | 11.7, 11.8, 11.6: no mark |
| Each step 40% uneven (a hand on a mouse) | 20 to 25 every frame, changing frame to frame | 11.3 to 11.8 every frame |

Shadow maps read within 1 of these in every row: this was in both kinds of shadow. The owner's editor draws Desert Homestead at 54 frames a second with 1 frame in 100 over a tenth longer than the rest, under a mouse; it was in the uneven row whenever he turned. **This is the likeliest source of the shimmer he sees in motion**, and of its being worse with ray traced shadows, whose one ray a pixel is noise until TAA has gathered it. It is for him to say whether it is gone.

The mend (`camera_change` in temporal.wgsl; [docs/rendering/temporal.md](../../../docs/rendering/temporal.md)): the camera's own change of a still surface's motion, from this frame's view and the two before it, is taken out of the difference. With the camera still or keeping its pace it is nothing, so a still view is the same pixel for pixel. `AXCENITY_TAA_PROBE=jumpy` is the rule as it was (the same pictures exactly, 0 of 404,190 pixels in nine frames compared). The plain-wall ghost tests turned out to pass with the rule removed altogether, so `taa_drops_the_history_of_what_a_moving_part_uncovers` was added first: a grey part over stripes, 12 levels off the stripes alone with the camera still and 15 with it turning unevenly, 37 with the history never dropped.

**What it costs**: 0.004 ms. Post-processing, which TAA is timed in, is 0.179 ms in the hero view and 0.184 in the crane view at 1920 × 1080 with it and 0.175 and 0.180 with `jumpy`, two runs each on the one build; the frame rates are 194.9 and 200.2 against 194.6 and 199.7, inside what two runs differ by.

**Not run**: the other four views, the tour, upscaling TAA in Desert Homestead (its tests pass), a release editor, another machine. Tests run: `cargo test -p axcenity-render` (510 passed), `cargo clippy --workspace --all-targets -- -D warnings`. The editor crate's tests were not run.

## Shadow views by mesh, lamp faces kept, and the porch lamp's lantern (2026-11-26, seventh session)

The sixth session's diagnosis of the owner's Profiler reading at dusk (10,607 draw calls, Shadows 4.10 ms, "z-fighting" on the front door) found three engine causes; the owner asked for all three to be fixed, with the picture kept where it should be. Everything here is from the still tool (`crate-s4`, `SHOT_COUNTS=1`) at 1920 × 1080, the owner's Ultra with TAA (`owner-ultra.json`; ray traced: `owner-rt-all.json`), the eight views of `step6/door-maps` (front, oblique, grazing and yard, by day and at dusk with the six lamps lit as `homestead.server.lua` lights them). Both builds drew a frozen copy of the project (the owner was saving it meanwhile, which made the first comparison wrong); "before" is the same engine built from a worktree at `7956a6b7` with the fifth session's changes. GPU and CPU times are one run each, the CPU's the mean of frames 8 to 31.

### What was changed

- **Each shadow view draws a mesh once** (`lighting::casters_in_views`): it sorts its casters by the material it draws them through and their mesh (one packed key, `caster_order`), not by the scene's order, which starts with the camera's distance band.
- **A lamp's face is drawn again only where it changed** (`renderer/lamp_shadows.rs`): its still casters' fingerprint is kept with its layer, and the same fingerprint keeps the layer. Swaying plants (the world's wind is 4.5, 0, −2.5) and posed casters move every frame: they're drawn every frame over a copy of the still casters, kept in a second depth array (100 MB at Ultra). Without that split only 5 of the 24 faces were kept, since every lamp reaches plants.
- **`ShadowStart`** on PointLight, SpotLight and RectLight: studs from the light before anything casts its shadows, for a light inside a fixture that's part of a larger mesh.

### Draws, triangles and time

The same pixels before and after in all sixteen stills (maps and ray traced), and with `AXCENITY_NO_LAMP_SHADOW_KEEP=1`.

| View | Draw calls | Shadow views' draws | Of those, lamp faces' after (faces kept of 24; drawn every frame, without keeping) | Triangles | Shadows (GPU) | Frame's thread (CPU) |
|---|---|---|---|---|---|---|
| Front, day | 7,826 → 3,745 | 5,776 → 1,695 | none | 13.0 M | 3.32 → 3.27 ms | 7.01 → 6.46 ms |
| Oblique, day | 6,957 → 3,701 | 4,751 → 1,495 | none | 10.5 M | 3.21 → 3.18 | 6.33 → 6.18 |
| Grazing, day | 7,027 → 3,725 | 4,830 → 1,528 | none | 10.9 M | 3.25 → 3.21 | 6.30 → 6.24 |
| Yard, day | 7,581 → 3,885 | 5,382 → 1,686 | none | 12.5 M | 3.05 → 3.03 | 6.92 → 6.73 |
| Front, dusk | 10,019 → 4,101 | 7,980 → 2,062 | 246 (24; 2,138) | 18.5 → 12.7 M | 4.80 → 4.02 | 8.28 → 6.71 |
| Oblique, dusk | 11,957 → 4,613 | 9,754 → 2,410 | 251 (24; 2,143) | 18.6 → 12.7 M | 5.31 → 4.18 | 9.36 → 7.84 |
| Grazing, dusk | 11,940 → 4,611 | 9,746 → 2,417 | 257 (24; 2,154) | 18.8 → 13.0 M | 5.34 → 4.28 | 9.21 → 7.92 |
| Yard, dusk | 9,692 → 4,266 | 7,496 → 2,070 | 251 (24; 2,046) | 17.9 → 12.4 M | 4.26 → 3.31 | 7.69 → 7.44 |

- The sorting itself costs the frame's thread 0.1 to 0.2 ms more in the `Casters` section (0.11–0.27 → 0.23–0.46 ms; a tuple key was 0.34–0.70 ms), and the passes' recording and encoding save more than that.
- Fewer draws save little GPU time by day (0.02 to 0.05 ms): the cascades' time is their triangles, not their draws. At dusk the lamps' faces save 0.78 to 1.12 ms of the Shadows pass, not the 1.4 to 1.5 ms all of them took: the swaying plants are still drawn into every face each frame, after a copy of 24 layers. With every ray traced effect on, the frame's GPU time at dusk is 25.9 → 25.2 ms (front) and 34.3 → 32.6 ms (oblique).

### The porch lamp's lantern

`PorchLight` sits 0.022 studs below the top of its lantern's brass, which is in `House.glb`'s one mesh with the door, so no part's reach can keep it out of the light's shadows: the brass reaches 0.29 studs above the light, 0.76 below and 0.2 to the sides. With `ShadowStart` set on the light in the shots (the project itself isn't changed), a lit plank of the door in the front and oblique views at dusk:

| `ShadowStart` | Shadow maps: brightness, pixel-to-pixel variation | Ray traced: brightness, variation |
|---|---|---|
| 0 (as now) | 15.1, 13.1% (the lantern's shadow across the door) | 32.6, 10.9% |
| 0.35 | 48.7, 8.8% | 48.7, 8.7% |
| 0.8 | 49.0, 8.7% | 48.9, 8.7% |

0.35 takes the lantern's shadow off the door and makes the ray traced door match the maps; 0.8 changes at most 0.03% of a view's pixels more. What's nearer the light than that no longer shades anything from it, so the lantern's cap no longer shades the porch ceiling above it. Crops: `target/cross-engine/homestead/step7/door-*-shadow-start.png`. The plank gaps are the asset's (left to the owner).

## Water: rays only with ray traced reflections, the ray scene kept, the editor's drags, the river's waves (2026-11-26, eighth session)

The owner picked four fixes from the seventh session's water report. Same machine, the still tool (`crate-s4`, and a "before" built from a worktree of `ff769d90`) on the frozen copy of the project in `target/cross-engine/homestead/step8/project`, 1920 × 1080, the owner's Ultra with TAA (`benchmarks/features/owner-ultra.json`), pinned to the V-cache cores. CPU is the frame's thread, frames 8 and on; GPU one frame's pass times. Shots, logs and pictures: `target/cross-engine/homestead/step9/`.

### The river view

| River view (water in view) | GPU before → after | Frame's thread before → after | Ray scene |
|---|---|---|---|
| No ray-query device | 9.58 → 9.50 ms | 4.15 → 4.17 ms | none |
| Ray-query device, every ray traced effect off | 13.31 → 9.90 | 9.26 → 4.18 (RayScene 3.12 → 0) | 23,532 instances → none |
| Ray traced reflections Medium | 13.34 → 13.21 | 9.61 → 9.56 | the same |
| Every ray traced effect on | 28.34 → 28.70 | 10.00 → 9.97 | the same |

Water traced rays on any device with ray queries, whatever the settings (`WaterMode::traces_rays`); now it needs ray traced reflections on, like every effect (ADR-0025). With them on the river costs what it did. The away and low views move alike (away, effects off: GPU 10.27 → 7.73, thread 6.91 → 3.61). The scene pass with the new waves is within 0.1 ms of before in every row.

A frame that traces nothing while an effect is on no longer frees the ray traced scene: it's parked with its BLASes (`parked_ray_scene`), so water, the sun or a light probe volume coming back builds none of the 1,495 meshes again (the 4,026 ms first frame); freed once every effect is off. Shown by a test (`a_frame_that_traces_nothing_keeps_the_meshes_built_while_an_effect_is_on`), not timed here: with the gate, water is no longer the only thing tracing in any of these views.

### The editor's drags

| Shot (frames 12 and on) | Raster device | Ray-query device, effects off | Ray traced reflections Medium |
|---|---|---|---|
| `WaterLevel` dragged, flooding on | 28.8 → 15.6 ms a frame (Uploads 15.35 → 0.26) | 39.0 → 15.6 | 39.1 → 25.8 (ray scene 1,561 → 2,155 meshes over the drag → 1,517 throughout) |
| Water brush held still (a stamp every 0.05 s) | 27.0 → 19.3 (draw list 7.16 → 0.93) | 36.0 → 19.0 | 36.2 → 28.5 |
| Water brush stroke (a stamp a frame) | 43.0 → 19.6 (draw list 19.62 → 0.94) | 52.2 → 19.6 | 52.5 → 29.4 |

- **The level drag**: a painted chunk's water mesh took a new key each time it was built, and the flood's level was in what it was built from, so every frame of a drag built 22 new meshes, uploaded them and left the old ones in the renderer and the ray traced scene. Now the key is the chunk's and the build is its version (rewritten in place, its BLAS too), and a chunk is built again only when the level crosses one of its painted cells (how many it covers is all the level changes of it).
- **The brush**: each stamp bumped the terrain's `revision`, which painted foliage is keyed by, so a Water stroke built the whole terrain's painted foliage again every frame (the 20 ms draw list). Foliage now follows `revision_apart_from_water`. A stamp also marked every chunk under the brush as changed whether a cell changed or not; it now writes and marks only the cells that change, and a chunk's mesh reads its neighbours only through the ring of cells around it. With that the stroke costs what a still frame does, so nothing is deferred or throttled (that would only make the water lag the brush).
- **Slider undo**: not a fault. A Terrain Studio slider's frames already merge into one undo step until the pointer is let go (`History::record`'s open gesture, sealed in `app.rs`); `dragging_a_water_slider_is_one_undo_step` now says so.

### The waves and the shore

- **Repetition**: the wave set at `water.wgsl`'s `water_waves` already had non-harmonic lengths and wide turns (the seventh session's "±0.6 rad" was out of date); the stripes came from one wave ruling the rest (heights 1, 0.54, 0.31, 0.19). Variation now moves the set from that even one (0: every crest alike, as before, 99% of the test sea's pixels unchanged) to a spread one: four moving waves of comparable height at the same root-mean-square roughness, lengths 1 : 0.773 : 0.587 : 0.411 (no small-fraction ratios), within ±35° of the direction plus a cross swell 75° off it. The ripples' two noise layers are turned (37°, −65°) off the noise lattice, and the normal's tilt flattens by up to 40% from 6 to 40 wave lengths away. Crops: `step9/crop-water.png` (before above), `ba-water.jpg`, `ba-low.jpg`. The near river loses its long thin parallel stripes; some fine parallel lines remain on the far stretch.
- **The shore**: a corner's waves are scaled by the water's depth under it, from the scene copy (`water_depth_under`, `water_shore`: none at the shore, all from four times `WaveHeight` down), and the pixel's normal calms with them; from Medium reflection quality up (Low has no copy). In the low view the swell no longer rises over the far bank.

### `ShadowStart` on the porch lamp

`Workspace/Lights/PorchLight` in the owner's project (`~/Projects/Axcenity Projects/Desert Homestead/world.json`) has `ShadowStart` 0.35, the value the seventh session's door crops were taken at. `LampTable` and `LampBedroom` are unchanged.

**Not run**: the editor itself (the drags are the still tool's `vary` and new `stamp` options, which do what the editor does to the world but not its undo recording), DirectX 12 or another card, the regression check. Tests run: `cargo test -p axcenity-render` (515 passed, 8 ignored), the ray tracing and water tests with `debug-views`, `axcenity-core`, `axcenity-terrain` and `axcenity-scene` library tests, the editor's terrain and legend tests, `cargo clippy --workspace --all-targets -- -D warnings`.

## Ray tracing in both engines, and where they stand (2026-11-27)

The owner asked for a ray traced setup in Unity and in the engine, both timed with ray tracing on and off. Same machine, `target/release/axcenity-player` built at f01da632, Unity's Linux player as on 2026-11-25, the six still views at 1920 × 1080, three runs each pinned to the V-cache cores (median shown, range in brackets), every run limited by the GPU (100% load). Runs: `target/cross-engine/homestead/runs/day27-*`.

### Why Unity traces no rays here

Three separate walls, each checked:

1. **HDRP traces rays only with DirectX 12** (Windows and some consoles). Unity's own feature table lists HDRP ray tracing on Linux as "No", and its Vulkan page says ray tracing isn't implemented for Vulkan. No project setting, Player setting or command-line flag turns it on. So the Linux player reports `SystemInfo.supportsRayTracing` false. That was correct, not a broken install.
2. **The Windows DirectX 12 player can be built here**: Windows Build Support (Mono) was installed through Unity Hub. `HomesteadImport.BuildWindows` (`unity/setup.sh windows`) builds `Build-Windows/` in 3.5 minutes with ray tracing allowed in the pipeline asset, and the asset is put back afterwards.
3. **But the Linux editor doesn't compile ray tracing shaders.** In that build every `.raytrace` shader is 0.0 kB, and Lit's ray tracing passes (`IndirectDXR`, `ForwardDXR`, `VisibilityDXR` and the rest) aren't compiled at all; only its raster `RayTracingPrepass` is. Unity has an open issue for this ("macOS/Ubuntu: multiple shader errors when switching to Windows build platform": the platform doesn't support ray tracing shader compilation). Running that player through Proton (vkd3d-proton turns DXR into Vulkan ray tracing on RADV) would give a working DirectX 12 device with no ray tracing shaders.

So HDRP's ray traced numbers need the Windows editor to build the player. The one clean way is the owner's Windows install on this machine: build with `HomesteadImport.BuildWindows` there, and run with the `-hs-set` switches below. The engine can be timed beside it on the same OS.

### What is ready for that run

- **The Unity port** (`HomesteadBench`'s `-hs-set`) gets `rtshadows=4`, `rtao=2` and `rtreflections=1`. Each is set to the work the engine's High does, not to HDRP's High presets: HDRP's High AO traces 8 rays 20 m long, and its High reflections trace every surface however rough. The sun traces 4 rays a pixel (screen-space shadows on, denoised). AO traces 2 rays a full-size pixel to 1.5 units, as many as the engine's 8 at half size. Reflections are one mirror ray (Performance mode) from surfaces smoother than 0.5, to 800 units (the engine's Ultra ray tracing distance). The camera's frame settings for those passes are forced on. The instances are `RayTracingMode.Static`, as nothing moves. The result's JSON says whether HDRP's ray tracing was live (`hdrp_ray_tracing`) and what was traced (`ray_traced`).
- **`run.py --unity-player windows`** runs `Build-Windows/DesertHomesteadHDRP.exe` through GE-Proton 11-14 (`~/.local/share/proton-ge`), with its own prefix. Paths are given as `Z:` paths, and the sensors follow the game's process, not Proton's wrapper. It hasn't been run: running Proton was refused by this session's permission check, and without ray tracing shaders it could only time the raster frame through a translation layer.

### The frame rates

Rasterized, the owner's Ultra (`owner-ultra.json`) against Unity's Linux Vulkan player:

| View | Axcenity | Unity HDRP | Unity ÷ Axcenity | Axcenity GPU ms | Unity GPU ms |
|---|---|---|---|---|---|
| hero | 178.3 (137) [178–179] | 237.0 (218) | 1.33× | 5.44 | 4.12 |
| mailbox | 178.3 (155) [175–179] | 232.2 (209) | 1.30× | 5.44 | 4.18 |
| porch | 218.7 (159) [215–219] | 236.5 (226) | 1.08× | 4.40 | 4.12 |
| truck | 203.1 (157) [200–204] | 227.1 (199) | 1.12× | 4.75 | 4.29 |
| windmill | 225.4 (162) [223–225] | 258.4 (223) | 1.15× | 4.27 | 3.75 |
| crane | 182.3 (150) [181–182] | 251.0 (224) | 1.38× | 5.31 | 3.89 |

Axcenity with ray tracing (Unity: none possible here):

| View | Ultra | Traced shadows and AO (`owner-rt-shadows-ao.json`) | Everything traced (`owner-rt-all.json`) | Target |
|---|---|---|---|---|
| hero | 178.3 | 109.5 (105) [108–110] | 108.6 (103) | 90 / 60 |
| mailbox | 178.3 | 93.8 (90) [93–94] | 93.2 (89) | 90 / 60 |
| porch | 218.7 | 131.7 (123) [130–132] | 131.1 (125) | 90 / 60 |
| truck | 203.1 | 144.0 (129) [142–144] | 141.7 (132) | 90 / 60 |
| windmill | 225.4 | 108.1 (103) [107–108] | 108.8 (104) | 90 / 60 |
| crane | 182.3 | 107.6 (104) [108–108] | 108.0 (104) | 90 / 60 |

- **The 90 target for traced shadows and AO is met in all six views** (94 to 144). On 2026-11-26 they were 84 to 117, with the crane view at 87.5 and the mailbox at 84.5. With everything traced, the views are 93 to 142, against 60 (100 for this project): the mailbox view is under 100.
- **Where the traced frame goes** (hero, windmill, crane): ambient occlusion 2.55 to 2.86 ms (0.05 with screen space), the sun's rays 1.79 to 2.79 ms, the acceleration structures 0.47 to 0.76 ms, reflections 0.07 to 0.23 ms. The sun's cascades go from 1.2 to 1.3 ms down to 0.4 to 0.5 ms, because the near cascades aren't drawn under rays. **Traced AO is now the largest ray traced cost**, more than the shadows, at half size: the next thing to profile on this track.
- The traced frames are even: 1% lows within 4 to 10% of the averages, against 13 to 28% at raster Ultra (Unity's: 4 to 14%).

### Rasterized: slower than on 2026-11-26, and why

The raster views are 7 to 10% slower than the fourth session's table (hero 196.1 → 178.3, windmill 245.5 → 225.4; the fifth to eighth sessions didn't time the six views). Against that session's runs (`t5-default`), the GPU frame is 0.36 to 0.56 ms longer: the scene pass 0.17 to 0.40 ms, spread over everything it draws (terrain +0.11 to +0.19, items +0.08 to +0.10, scattered items +0.10 to +0.12), the sun's shadows +0.06 to +0.11, and the new screen-space reflections pass 0.05. That pattern is heavier per-pixel shading, not one draw gone wrong: `lighting.wgsl` grew by 300 lines in f01da632 (micro-shadowing, glossy leaves, the reflections' wet ground and sky visibility). Which of those costs what isn't measured here. Unity's port has none of them and no screen-space reflections, so a part of the raster gap is features Unity isn't drawing in this comparison.

### Against Unity, what else was read

| | Axcenity Ultra | Axcenity traced shadows and AO | Unity HDRP |
|---|---|---|---|
| Video memory (process) | 2.87 to 2.97 GB | 3.38 to 3.47 GB | 3.84 to 3.85 GB |
| CPU time used | 2.1 to 2.8 cores | 1.5 to 2.5 cores | 4.9 to 6.7 cores |
| Card power | 273 to 300 W | 297 to 302 W | 242 to 269 W |
| Frame's thread (Unity: main thread) | 3.62 to 4.46 ms | 5.55 to 6.54 ms | 1.53 to 1.66 ms |

**Not run**: HDRP's ray tracing (above), the tour, 2560 × 1405, the regression check (`axcenity-bench-check`), the Windows DirectX 12 player through Proton. No engine code was changed.

## Unreal Engine 5 beside the two (2026-11-28)

> **Corrected 2026-11-29**: the Unreal numbers in this section are of a smaller picture than the window: the port left Unreal's screen percentage at its default, which scales by the display's rows (about 75% at 1080p and 62% at 1405p and 1440p). Like-for-like numbers are under "Every engine at its full size".

The owner asked for the scene in Unreal Engine 5.9, timed as Unity and Axcenity are. How the port is built and what is the same: README.md, "The Unreal Engine 5 port". In short: the Unity port's dump, every mesh, level, texture and placement the same, the engine's level-of-detail and cull rules, cascaded shadow maps, TAA, SSAO, volumetric fog and clouds, no Lumen and no ray tracing, the packaged Shipping build.

All three timed the same day, one run at a time, the engines taking turns, three runs each, pinned to CPUs 0-7 and 16-23, vsync off, every run limited by the GPU (98 to 100% load): Axcenity built at origin/main 4ecf2a40 with `owner-ultra.json` (fresh project copies, cooked with `axcenity-editor --cook`; its runs were timed again an hour later, see the last bullet); Unity's Linux Vulkan player as on 2026-11-25; Unreal 5.9.0 preview (changelist 60738873), Vulkan (RADV). The six views' pictures, Axcenity and Unity as on 2026-11-25 and Unreal from the first run: `~/Projects/Unreal Projects/Desert Homestead UE/Comparison/all-views.jpg`. Runs: `target/cross-engine/homestead/runs/three-*`.

1920 × 1080 (frames a second, 1% low in brackets; range of the three runs after):

| View | Axcenity | Unity HDRP | Unreal 5.9 | Unity ÷ Axcenity | Unreal ÷ Axcenity | Ranges (Axcenity / Unity / Unreal) |
|---|---|---|---|---|---|---|
| hero | 185.6 (144) | 235.1 (226) | 182.7 (162) | 1.27× | 0.98× | 185–186 / 235–237 / 183–183 |
| mailbox | 185.1 (146) | 232.7 (223) | 191.3 (148) | 1.26× | 1.03× | 185–187 / 232–234 / 191–192 |
| porch | 228.4 (157) | 238.7 (217) | 195.1 (172) | 1.05× | 0.85× | 228–229 / 238–239 / 194–196 |
| truck | 209.0 (149) | 227.0 (185) | 170.9 (152) | 1.09× | 0.82× | 208–210 / 227–228 / 170–171 |
| windmill | 240.6 (162) | 257.9 (229) | 169.8 (152) | 1.07× | 0.71× | 240–241 / 257–258 / 169–171 |
| crane | 192.1 (137) | 250.6 (232) | 182.0 (161) | 1.30× | 0.95× | 191–192 / 250–252 / 181–182 |
| the tour, 61 seconds | 203.3 (140) | 219.6 (31) | 184.2 (151) | 1.08× | 0.91× | 203–204 / 219–220 / 184–184 |

2560 × 1405 (Unreal's window came out 2560 × 1440, the others' 2560 × 1405: Unreal draws 2.5% more pixels here):

| View | Axcenity | Unity HDRP | Unreal 5.9 | Unity ÷ Axcenity | Unreal ÷ Axcenity |
|---|---|---|---|---|---|
| hero | 143.6 (120) | 164.7 (159) | 169.0 (150) | 1.15× | 1.18× |
| mailbox | 144.2 (129) | 163.5 (158) | 182.8 (161) | 1.13× | 1.27× |
| porch | 192.0 (136) | 167.5 (162) | 183.3 (163) | 0.87× | 0.95× |
| truck | 175.0 (132) | 160.7 (155) | 164.2 (146) | 0.92× | 0.94× |
| windmill | 205.3 (142) | 180.0 (162) | 161.4 (144) | 0.88× | 0.79× |
| crane | 148.7 (121) | 173.4 (159) | 170.2 (149) | 1.17× | 1.14× |
| the tour, 61 seconds | 162.9 (123) | 156.8 (31) | 173.6 (145) | 0.96× | 1.07× |

The tour shot by shot, leaving out the half second after each cut (1920 × 1080, then 2560 × 1405):

| Shot | Axcenity | Unity | Unreal | Axcenity 1405 | Unity 1405 | Unreal 1440 |
|---|---|---|---|---|---|---|
| hero | 185.3 (142) | 234.6 (221) | 182.3 (160) | 148.6 (123) | 163.3 (156) | 169.3 (150) |
| mailbox | 176.0 (168) | 221.6 (202) | 183.9 (163) | 132.9 (126) | 153.4 (146) | 174.8 (155) |
| porch | 228.5 (206) | 228.6 (204) | 187.9 (166) | 189.0 (171) | 159.3 (147) | 177.4 (158) |
| truck | 201.5 (192) | 219.3 (191) | 172.0 (148) | 164.1 (155) | 153.3 (142) | 160.5 (142) |
| windmill | 264.7 (219) | 276.2 (206) | 206.5 (147) | 223.0 (182) | 191.0 (152) | 196.6 (143) |
| crane | 191.3 (181) | 244.3 (174) | 178.6 (160) | 149.8 (144) | 170.2 (148) | 169.9 (151) |

What the machine was doing (the median runs, 1920 × 1080; at 2560 × 1405 the CPU and memory numbers are within a tenth):

| | Axcenity | Unity HDRP | Unreal 5.9 |
|---|---|---|---|
| GPU frame | 3.98 to 5.23 ms | 3.76 to 4.28 ms | 4.75 to 5.54 ms |
| GPU frame at 2560 × 1405 (Unreal 1440) | 4.70 to 6.77 ms | 5.43 to 6.11 ms | 5.10 to 5.88 ms |
| CPU per frame | frame thread 3.75 to 4.53 ms | main 1.54 to 1.67 + render 2.35 to 2.83 ms | game 0.14 + render 0.72 to 0.75 + RHI 2.12 to 3.02 ms |
| CPU time used | 2.2 to 2.9 cores | 4.9 to 6.8 cores | 1.2 to 1.5 cores |
| Video memory (process) | 2.9 GB (3.2 at 2560 × 1405) | 3.8 GB (4.2) | 2.3 GB (2.5) |
| Memory | 2.7 to 2.9 GB | 1.5 GB | 1.1 GB |
| Card power | 262 to 295 W | 242 to 264 W | 235 to 260 W |

- **Unreal is behind at 1920 × 1080 and level or ahead at 2560 × 1405.** Its GPU frame grows by 0.26 to 0.46 ms with 1.7 times the pixels (1.8 for Unreal's window; hero 5.11 → 5.57 ms), Axcenity's by 0.72 to 1.56 ms and Unity's by 1.67 to 1.83. So most of Unreal's frame here doesn't depend on the window's size: about 4.5 ms (hero, worked out from the two sizes), against Axcenity's about 3 and Unity's about 1.6. With the engine's levels of detail and cull rules imposed (no Nanite) and every plant an instance its GPU culls and picks a level for, that fixed part is where Unreal's time goes. Which of its passes it is wasn't measured: a Shipping build has no GPU profiler.
- **Where each is ahead**: at 2560 × 1405 Unreal in the hero and mailbox views and the tour (wide views over the plants, where Axcenity's scene pass costs most), Axcenity in the porch, truck and windmill views (close or sky-filled), Unity in the crane view; at 1920 × 1080 Unity in every view. Unreal's frames are the most even: its 1% lows are 77 to 89% of its averages, Axcenity's 67 to 89%; and in the tour Unity's cuts cost it a 1% low of 31.
- **Unreal uses the least of the machine**: 1.1 to 1.5 cores (its game thread 0.14 ms, render thread 0.75 ms; the RHI thread, recording Vulkan, 2.1 to 3.3 ms), 2.3 to 2.5 GB of video memory and 1.1 GB of memory.
- **Axcenity's first runs were of uncooked copies**: made by hand without `axcenity-editor --cook`, they drew every texture uncompressed, 6.7 to 7.0 GB of video memory, 5.4 to 5.5 GB of memory and 4.3 s to the first frame, which looked like a regression since 2026-11-27 (the build of that day, f01da632, read the same on those copies). Cooked, the same views read 2.9 GB, 2.7 to 2.9 GB and 1.2 s, at frame rates 0.5 to 2% higher; the tables are those runs (`runs/three-*-uncooked-axcenity` keeps the first). `run.py` now cooks each copy before timing it.
- **Load** isn't compared: Unity's `load_ms` is its spawning of the instances (0.8 s), Unreal's the process's start to its first frame (0.9 s), and Axcenity's launch to first frame 1.2 s, three different things.
- **Not done**: Unreal with Nanite, Lumen, virtual shadow maps or TSR (what a project made for Unreal would use; this port imposes the engine's rules instead), its ray tracing, the plants' sway (none in either port), the ablations (`ablate.sh` runs Axcenity and Unity only), and a look at Unreal's frame pass by pass.

## Every engine at its full size (2026-11-29)

Benchmark requests R1 to R3 (`docs/research/performance-initiative/benchmark-requests.md`), for the performance initiative and the realism pass: the three engines at 1280 × 720, 3840 × 2160 and exactly 2560 × 1440, on origin/main e50f0afc with `owner-ultra.json`, three runs each, the engines taking turns, pinned to CPUs 0-7 and 16-23, vsync off. Each engine drew on a headless mutter virtual monitor (`dbus-run-session -- mutter --headless --wayland --virtual-monitor WxH`) sized so its picture came out exactly at the asked size (Axcenity's window adds a 35-pixel title bar). Unity's run 3 at 2160 hung once when the machine slept and was run again.

**Unreal's screen percentage.** In Unreal 5.9 `r.ScreenPercentage.Default.Desktop.Mode` defaults to BasedOnDisplayResolution (`LegacyScreenPercentageDriver.cpp`), and `BaseEngine.ini`'s `[Rendering.AutoScreenPercentage]` maps 720 display rows to 720 rendered and 2160 to 1080: 100% at 720p, about 75% at 1080p, about 62% at 1440p, 50% at 2160p. The port's `[SystemSettings]` now sets `r.ScreenPercentage=100`, `r.ScreenPercentage.Default=100`, `r.ScreenPercentage.Default.Desktop.Mode=0` (Manual) and `r.DynamicRes.OperationMode=0`. With them the hero view's GPU time grows with the pixels (4.9 → 7.3 → 12.3 ms at 720p, 1440p and 2160p, against 4.9 → 5.5 → 6.5 at the default), and the ground's fine detail at 1440p measures 22.1 against Unity's 20.2 and the default's 12.4. "Port default" below is the old setting.

Frames a second, median of three runs, 1% low in brackets.

2560 × 1440:

| View | Axcenity | Unity | Unreal, port default | Unreal, 100% |
|---|---|---|---|---|
| hero | 143.3 (133) | 162.1 (149) | 168.3 (148) | 130.2 (117) |
| mailbox | 144.2 (134) | 160.5 (146) | 180.6 (160) | 138.7 (126) |
| porch | 190.3 (155) | 163.8 (158) | 181.5 (162) | 143.6 (127) |
| truck | 173.1 (149) | 158.8 (153) | 162.2 (144) | 125.5 (112) |
| windmill | 206.7 (166) | 177.7 (169) | 158.8 (142) | 119.9 (110) |
| crane | 148.4 (135) | 171.2 (161) | 168.5 (150) | 124.3 (114) |
| tour | 162.3 (123) | 150.7 (29) | 172.0 (143) | 130.5 (110) |

3840 × 2160:

| View | Axcenity | Unity | Unreal, port default | Unreal, 100% |
|---|---|---|---|---|
| hero | 87.4 (79) | 83.4 (81) | 145.2 (131) | 78.3 (74) |
| mailbox | 88.6 (81) | 82.0 (77) | 154.7 (140) | 83.5 (78) |
| porch | 125.8 (120) | 82.1 (81) | 161.8 (144) | 90.8 (84) |
| truck | 113.3 (109) | 82.3 (81) | 141.1 (127) | 79.8 (76) |
| windmill | 140.9 (132) | 90.4 (89) | 134.0 (122) | 73.7 (70) |
| crane | 90.2 (88) | 85.5 (84) | 141.6 (127) | 74.1 (70) |
| tour | 101.1 (75) | 79.6 (25) | 146.1 (125) | 78.1 (70) |

1280 × 720 (both Unreal builds render at 100% here and match within 1 to 2 frames a second):

| View | Axcenity | Unity | Unreal |
|---|---|---|---|
| hero | 233.4 (179) | 322.0 (257) | 191.9 (168) |
| mailbox | 240.7 (183) | 321.1 (266) | 201.2 (178) |
| porch | 245.4 (181) | 314.2 (278) | 202.8 (178) |
| truck | 232.2 (176) | 312.1 (254) | 181.9 (162) |
| windmill | 246.4 (190) | 336.6 (221) | 179.2 (159) |
| crane | 207.7 (174) | 333.7 (225) | 191.8 (169) |
| tour | 228.1 (161) | 300.4 (35) | 195.2 (160) |

- **Against Unreal at 100%**, Axcenity is ahead in every view at every size: Unreal's frame rate is 0.58 to 0.96 times Axcenity's at 1440p, 0.52 to 0.94 at 2160p and 0.72 to 0.92 at 720p.
- **Against Unity**, Axcenity is ahead at 2160p: a little in the busy views (hero, mailbox and crane: Unity 0.93 to 0.95 times Axcenity's frame rate) and 27 to 56% in the porch, truck, windmill and the tour. At 1440p it is ahead in those four and behind in hero, mailbox and crane (Unity 1.11 to 1.15 times faster); at 720p Unity is 1.28 to 1.61 times faster.
- **At 720p Axcenity is held by its frame's thread**: about 4 ms of frame thread against 3.3 to 4.0 ms of GPU time, the GPU 87 to 99% busy (the performance initiative's work).
- **Unity's tour 1% low** (25 to 35 at every size) is one hitch in its tour, in every run.
- **Video memory at 2160p**: Axcenity 3.5 GB, Unity 5.6 GB, Unreal 3.4 GB at 100% (2.8 GB at the default); at 720p Axcenity 2.8 to 2.9 GB, Unity 3.5 GB, Unreal 2.3 GB.
- The full tables (GPU ms, CPU, video memory, RAM and passes) are on the owner's desktop: `target/r1-collect.md`, `target/three-2160-collect.md` and `target/three-1440-matched-collect.md`.

## Ray tracing against Unreal 5.9, and the three engines again (2026-12-01)

The owner asked for a whole-engine benchmark pass against the other engines, then a ray traced comparison with Unreal on identical scenes (Unity traces no rays on Linux). Same machine and method as 2026-11-29: the RX 9070 XT on Fedora (RADV 26.2.7), pinned to CPUs 0-7 and 16-23, three runs each, the engines taking turns, exact sizes through headless mutter virtual monitors. Axcenity at `52f3fe0` (main c35022b1 plus this harness).

**Unreal's ray traced build.** `unreal/setup.sh rt` builds a second project (`Desert Homestead UE RT`) with `Config/RayTracing.ini` merged in (`merge_ini.py`). It turns on ray tracing, the path tracer and mesh distance fields, and makes the read-only `r.RayTracing.AmbientOcclusion.Supported=1` true. The import, given `-HomesteadRayTracing`, keeps distance fields and Lumen cards for the parts. `HomesteadBench` takes `-hs-cvars=name=value;...`, and its JSON reports every cvar asked for as the engine read it back, `null` for one 5.9 doesn't have, and a `missing` list (a Shipping build writes no log). Its `-hs-set` keys: `gi`, `refl`, `rtspp` (the sun's samples a pixel), `sunangle`, `rtao` (the post-process volume's RTAO, radius 1.5 studs) and `pathtrace` (the path tracer's samples).

What Unreal 5.9 really does, from its source:
- RTAO is deprecated. It needs the read-only switch above, the post-process volume's RayTracingAO with an intensity, and the full RT pipeline, and never runs under Lumen GI.
- Lumen's hardware rays are one switch, `r.Lumen.HardwareRayTracing`, with `LightingMode` 0 (surface cache), 1 (hit lighting for GI and reflections) or 2 (reflections only). The per-feature cvars older docs name don't exist.
- Distance-field AO and shadows turn on by themselves once distance fields exist. The ray traced configs turn them off (`r.DistanceFieldAO=0;r.DistanceFieldShadowing=0`), which took the RT build's raster from 125 to 139 at 1080p.

`run.py --rt <config> --engine pair` runs both. Both reach 800 studs (28,000 cm).

| Config | Axcenity (`benchmarks/features/`) | Unreal |
|---|---|---|
| raster | `owner-ultra.json` | the RT build, no ray traced pass |
| shadows | `owner-rt-shadows.json` (4 rays a pixel) | `r.RayTracing.Shadows=1`, `rtspp=4` |
| shadows-ao | `owner-rt-shadows-ao.json` | and `rtao=2` |
| reflections | `owner-rt-all.json` | and Lumen hardware reflections (`LightingMode=2`, up to roughness 0.5) |
| full | `owner-rt-full.json` (and ray traced GI) | Lumen hardware GI and reflections, hardware short-range AO |
| software-gi | `owner-sw-gi.json` (GI traced in software, no ray queries) | Lumen software GI and reflections |

### Rasterized, all three

Frames a second, median of three runs (P1, `target/rtvu/p1-*.md` on the owner's desktop). Unreal is the 100% build.

| View | Axcenity 1440 | Unity 1440 | Unreal 1440 |
|---|---|---|---|
| hero | 124.8 | 163.6 | 130.3 |
| mailbox | 124.2 | 161.9 | 139.5 |
| porch | 164 | 166 | 145 |
| truck | 151 | 159 | 126 |
| windmill | 183 | 178 | 120 |
| crane | 129 | 171 | 124 |
| tour | 142 | 152 | 131 |

At 2160p the hero is 75 / 83 / 78 and the windmill 125 / 90 / 74. At 720p the hero is 205 / 326 / 193.

Unity and Unreal match 2026-11-29. Axcenity is 12 to 14% slower, and that is the engine: e50f0afc, built and run the same day, gave the hero 143.3. Of the hero's 1.00 ms more GPU time:
- the camera reflection probe (RP5): 0.39 to 0.44 ms, every frame. Resting it while the camera is still is PR #579: measured afterwards, the probe goes 0.45 to 0.08 ms in still views (hero 125.3 to 131.0 FPS, windmill 183.4 to 195.4, crane 129.6 to 135.6), the tour is unchanged and the picture is the same (max 1 of 255).
- RP1 grounding: 0.20 ms.
- RP6 aerial perspective: 0.17 ms.
- About 0.22 ms in the scene pass, not yet split (RP3's specular occlusion or RP4's anti-tiling).

### Ray traced, Axcenity and Unreal

2560 × 1440, three runs each (P2, `target/rtvu/p2-<config>.md`). GPU ms a frame, the mean of the five still views (hero, mailbox, porch, windmill, crane), and the tour's frames a second with its 1% low:

| Config | Axcenity GPU ms | Unreal GPU ms | Axcenity tour | Unreal tour |
|---|---|---|---|---|
| raster | 6.90 | 7.26 | 141.6 (103) | 129.9 (101) |
| shadows | 7.49 | 13.35 | 112.3 (55) | 74.4 (60) |
| shadows-ao | 9.10 | 16.49 | 95.5 (52) | 60.2 (51) |
| reflections | 9.09 | 17.69 | 95.7 (64) | 56.4 (48) |
| full | 9.62 | 18.00 | 91.2 (62) | 55.3 (47) |
| software-gi | 9.50 | 9.17 | 102.2 (59) | 103.9 (79) |

- **With anything traced, Axcenity runs at 1.6 to 2.1 times Unreal's frame rate.** Unreal's ray traced sun shadows add 5 to 7 ms (Axcenity's 0.3 to 1.4: traced shadows let it draw lighter shadow maps). RTAO adds about 3 ms in Unreal and 1 to 2 in Axcenity. Lumen's hit-lit reflections add 1.2 ms (Axcenity's about 0), and changed only 0.6% of the 1080p hero's pixels. Lumen's hardware GI adds about 0.3 ms, Axcenity's 0.4 to 0.5.
- **With nothing traced, Unreal's ray traced build costs nothing**: hero 129.6 against the plain build's 130.4.
- **Software GI is where Unreal is ahead.** Lumen's costs 1.9 ms over raster with still-view 1% lows of 95 to 102. Axcenity's costs 2.6 on average (3.9 at hero, mailbox and porch), and its still-view 1% lows are 56 to 64. The per-frame timelines show the GI pass going 1.6 to 7.7 ms and back every 32 frames at the porch: one round of the camera's finest probe grid, taken in index order. Spreading single probes over the grid (first version of PR #607) took the saw-tooth away but was slower everywhere (A/B against main 3292d1db: hero 104.2 to 92.5 FPS, porch 100.6 to 75.0, GI pass median at the porch 2.74 to 7.65 ms, 1% lows no better, the same picture): scattered probes lose the cache locality neighbours' rays share. It also confirmed the hero's slow pair every 96 frames is the far grid's GI trace. #607 was merged in that first form. Runs of 16 neighbouring probes from each quarter of a grid (#668, closed) cost less but were still slower than the plain order (porch 100.8 to 89.6 FPS, GI median 2.73 to 5.11 ms, 1% lows unchanged), so #670 puts the plain order back; the next idea is a ray budget a frame.
- **Axcenity's ray traced tour halves its 1% low** (103 to 52 to 64) while its median drops 20 to 35%. All six shadows and shadows-ao runs stall the frame thread in "Ray traced scene" on the same three frames: 105 to 123 ms, 51 to 64 ms and 32 to 40 ms, as new meshes come into the ray scene. That section's median is 1.87 ms. Which step stalls is still to be timed (`AXCENITY_RAY_STEP_TIMES`).
- At the 1080p hero, turning ray tracing on took Axcenity's frame thread from 4.2 to about 6.3 ms.

The implementation plan drawn from these runs (RV1 to RV16) is in the owner's report.

## What these numbers don't cover

- One scene, one machine, one driver. A scene with many lights, characters or indoor views would exercise other parts of the engines.
- Unreal is set feature by feature too, and the engine's levels of detail and cull rules imposed on it, which is not how an Unreal project of this scene would be built (Nanite, Lumen, virtual shadow maps, TSR).
- Unity's plants don't sway, and its shadows follow cut-outs. The first saves it work and the second costs it. The no-wind run above bounds the first.
- HDRP is set to match the engine's settings feature by feature, not tuned by a Unity specialist, and the engine's levels of detail and cull rules are imposed on it. A project built for Unity would use its terrain's own trees and details, and would look and run differently.
- The ablations and experiments are one run each (the three-run tables' ranges are within 2%).
- The pictures are compared by eye and by mean brightness, not pixel by pixel.
