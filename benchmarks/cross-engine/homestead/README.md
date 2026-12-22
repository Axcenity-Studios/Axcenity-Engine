# Desert Homestead: Axcenity against Unity HDRP and Unreal Engine 5

The owner's showcase scene, Desert Homestead, rebuilt in Unity's High Definition Render Pipeline from what Axcenity itself draws, and both timed at the same views on the same machine. [XB10k](../README.md) compares engines on parts, physics and scripts; this compares the renderers on a real outdoor scene: 65,490 placed things (116,048 drawn items, 65,000 of them painted foliage with three levels of detail), two terrains, a 210,000-triangle house, cascaded sun shadows, volumetric fog and clouds.

Since 2026-11-28 the same scene is also rebuilt in Unreal Engine 5.9 from the same dump and timed the same way ("The Unreal Engine 5 port" below), and since 2026-12-22 in Godot 4.8 ("The Godot 4 port").

Results and what they say about the engine are in [results.md](results.md).

A review of the scene's own materials, and a pass that fixes a few of them on a copy (never the project, so the engines keep comparing the same scene): [materials/README.md](materials/README.md).

## How the port is made

Nothing is placed by hand, and no model is imported a second time through another importer.

1. `dump/dump.sh <project> <dump folder> assets/sequences/Tour.sequence.json` builds a small program against the engine (as the project's own `authoring/shot` does) that loads the project, builds the renderer's draw list and writes it out: every mesh with the simpler copies the engine draws at a distance (its own and the ones `meshopt` makes), every texture, every material, every item's transform, cull distance and whether it casts a shadow, the sun, and the tour's camera at each sixtieth of a second.
2. `export_terrain.py <project> <dump folder>` writes the two terrains' heights, paint and layer textures (each layer's mask map packed as Unity reads it).
3. `unity/setup.sh import` copies `unity/Assets/Homestead` into the Unity project and runs `HomesteadImport.Import` in the editor, headless: textures in the formats the engine gives the GPU (BC7, BC5 for normal maps), an HDRP Lit material per engine material, one mesh per model and level of detail (a submesh per primitive), two Unity Terrains, the sun, the look and the scene.
4. `unity/setup.sh build` builds the Linux player.

The Unity project is not in the repository (it is 6 GB with its import cache): `~/Projects/Unity Projects/Desert Homestead HDRP`, with the dump in its `Dump` folder. To make it again: create an HDRP project from Unity Hub's template, turn off **Auto Graphics API for Linux** in Player settings and leave Vulkan as the only one (see "Unity on Linux" below), then run the four steps.

The engine's space is right-handed and Unity's left-handed. Everything is turned over in X (meshes, places, the terrain, the sun, the camera), so Unity draws the engine's picture and not its mirror image.

## What is the same

| | Axcenity | Unity |
|---|---|---|
| Geometry | The engine's meshes | The same corners and triangles, from the dump |
| Levels of detail | A simpler copy below 30% and 12% of the screen's height (its bounding sphere's), cross-faded | A LODGroup per thing with the same sphere and the same two sizes, cross-faded |
| Foliage culling | Past a distance set by the plant's size, 60 to 1,500 studs | The same distance, as the LODGroup's last size for the field of view in use |
| Foliage shadows | Through the leaves' cut-outs (since 2026-11-26), whole to 35% of the cull distance (then thinning to none at 45%, see below) | Through the cut-outs, none past 35%, as a second renderer without shadows for the far part of each level |
| Textures | BC7, BC5 normal maps, full size | The same images in the same formats |
| Terrain | Its own, from `heights.png` and seven painted layers | Unity's Terrain from the same heights and weights, eight-layer TerrainLit, layers mixed by weight |
| Sun shadows | 4 cascades of 4096², to 300 studs, percentage-closer soft shadows, contact shadows | 4 cascades at HDRP's Ultra (4096²), to 300 units, High filtering (PCSS), contact shadows |
| Anti-aliasing | TAA | TAA |
| Ambient occlusion | Screen space, High | HDRP's screen-space ambient occlusion |
| Fog | Height fog lit by the sun through its shadows (a 160 × 90 × 64 grid) | HDRP fog with volumetric fog |
| Clouds | Volumetric, 64 steps and 6 toward the sun, casting shadows | HDRP Volumetric Clouds, 64 steps and 6 light steps (its defaults), casting shadows |
| Post-processing | Filmic tone mapping, bloom, vignette, color correction | Neutral tone mapping, bloom, vignette, color adjustments |
| Camera | Near 0.1, far 5,000, the tour's field of view | The same |
| Window | A Wayland window, vsync off | A Wayland window (`SDL_VIDEODRIVER=wayland`), vsync off |

Axcenity runs at the owner's Ultra settings, `benchmarks/features/owner-ultra.json`: no ray tracing and no real-time GI. Unity's player is the release (non-development) Mono build, with the GPU Resident Drawer and GPU occlusion culling on: they are Unity's own way to draw this many copies, and a Unity project of this scene would use them.

## What differs, and which way it leans

- **Wind.** The engine sways every plant in the vertex shader (and its shadow, and its motion vectors). HDRP's Lit shader has no vertex animation, and the port doesn't add a Shader Graph for it, so Unity's plants stand still. This saves Unity work: the vertex shader's sway and an object motion vector pass over the foliage.
- **Cut-out shadows.** The same since 2026-11-26: both shadow passes follow the leaves' cut-outs. Until then the engine's rasterized shadows drew each card whole, which was cheaper and looked heavier; the tables of 2026-11-25 and the first two sessions of 2026-11-26 were measured that way.
- **Where a plant's shadow ends.** Both cast it whole to 35% of the plant's cull distance. Since 2026-11-26 (the fourth session) the engine's then thins out to nothing at 45%, so shadows don't pop as the camera moves; the port's still ends at 35% (`ShadowReach` in `HomesteadWorld.cs`). The engine draws 1,700 to 2,400 more shadow caster draws a view for it, 0.07 to 0.11 ms: its cost, and Unity's tables of 2026-11-25 don't have it.
- **Leaves.** The engine lets light through leaves with its own term; Unity's leaves use HDRP's translucent material with its foliage diffusion profile.
- **Sun rays, dust.** The engine's screen-space sun rays and the two dust emitters have no counterpart in the port. Axcenity's cost, and not small where the dust is in view: 0.34 to 0.42 ms of GPU time in the hero and mailbox views at 1920 × 1080 (results.md, "After step 2").
- **Scripts.** The still views run no scripts in either engine. In the tour the engine's script turns the windmill, rocks the chair and rolls a tumbleweed; Unity's tour moves only the camera, the lens and the fades.
- **Cloud shape and place.** Each engine's own clouds, so a cloud's shadow may lie on the mountains in one picture and not the other.
- **Terrain detail.** Each engine's own terrain mesh and level of detail. The engine's anti-tiling and height blend are left out of Unity (HDRP's height blend picks one layer instead of mixing).
- **Units.** One Unity unit is one stud (0.35 m). HDRP's sky and fog read it as a metre; their numbers are set by eye.
- **Ray tracing.** Unity traces no rays on this machine, so only the rasterized configuration is compared and Axcenity's ray traced configurations are timed alone. See "Ray tracing" below.
- **Screen-space reflections** (since 2026-11-26) and the engine's later shading (micro-shadowing, glossy leaves) have no counterpart in the port: Axcenity's cost.

## The look

HDRP's lighting is in physical units and the engine's is not, so the sun (100,000 lux), the fixed exposure (EV 14.55), the sky's own exposure (+2.15 stops) and the fill light (0.3 of the sky's) were set by eye and by the pictures' mean brightness, against the engine's own stills of the same six views (`authoring/shot`). They change what the picture looks like and not what is drawn. `HomesteadBench`'s `-hs-set` changes them for one run without a rebuild.

## How it is timed

`run.py` runs one benchmark at a time, the engines taking turns, each pinned to the same cores (`taskset -c 0-7,16-23`, the 9950X3D's V-cache cores).

- **Six still views**: the tour's camera at one moment of each shot (5.5, 15.5, 25, 35, 45 and 58 seconds). In Axcenity each is a copy of the project standing still (no scripts, the tour not playing) with a three-line LocalScript that places the camera; in Unity the same numbers on the command line. 1,800 frames after the warm-up (60 frames in Axcenity, 240 in Unity).
- **The tour**: its first 61 seconds, the six daytime shots, with its cuts, lenses and fades, at a sixtieth of a second of game time a frame in both (`--bench`, `Time.captureFramerate`). The dusk time-lapse is left out.
- **Frame time** is the time between the starts of consecutive frames as each engine's own clock has it (Axcenity's timeline file, a `Stopwatch` in Unity), vsync off. FPS is frames over their time; the 1% low is the rate of the slowest hundredth.
- **The machine**, read five times a second while frames are measured: the card's load, power, clock and memory (`/sys/class/drm/card1`), the process's memory on the card (`fdinfo`), its CPU time over all threads and its memory.
- Three runs of each; the tables show the run with the median frame rate and the range.
- `--mutter` (since 2026-12-22) runs each engine on its own headless mutter with a virtual monitor sized so its picture is exactly `--size` (the title bar of Axcenity's and Unity's windows added, none for Unreal's and Godot's), mutter on the other cores (8-15, 24-31), the sensors following the player by name. It replaces `--unity-size` and running by hand on virtual monitors as on 2026-11-29.

Each dump goes in its own folder beside the Unity project (`Dump` was written 2026-11-25, `Dump-2026-12-22` on 2026-12-22); `HOMESTEAD_DUMP` names the one the ports are made from and `run.py` reads the tour from, and `unity/setup.sh` passes it to the importer (`-homesteadDump`). Since the 2026-12 dumps some plants have a third simpler copy (their far cut-out copy); every port draws it below 5% of the screen's height, as the engine does.

```bash
benchmarks/cross-engine/homestead/dump/dump.sh "$HOME/Projects/Axcenity Projects/Desert Homestead" "$HOME/Projects/Unity Projects/Desert Homestead HDRP/Dump" assets/sequences/Tour.sequence.json
python3 benchmarks/cross-engine/homestead/export_terrain.py "$HOME/Projects/Axcenity Projects/Desert Homestead" "$HOME/Projects/Unity Projects/Desert Homestead HDRP/Dump"
benchmarks/cross-engine/homestead/unity/setup.sh both
cargo build --release -p axcenity-player
python3 benchmarks/cross-engine/homestead/run.py --size 1920x1080            # both engines, stills and the tour
python3 benchmarks/cross-engine/homestead/run.py --size 2560x1440 --unity-size 2560x1405   # the larger window (GNOME makes it 2560 x 1405)
python3 benchmarks/cross-engine/homestead/unreal/prepare.py "$HOME/Projects/Unity Projects/Desert Homestead HDRP/Dump"
benchmarks/cross-engine/homestead/unreal/setup.sh import                    # an editor window opens, imports and quits
benchmarks/cross-engine/homestead/unreal/setup.sh package
python3 benchmarks/cross-engine/homestead/run.py --engine all --size 1920x1080 --label three   # the three engines
python3 benchmarks/cross-engine/homestead/collect.py ultra-1920x1080          # the tables
benchmarks/cross-engine/homestead/ablate.sh                                   # one feature off at a time, both engines
benchmarks/cross-engine/homestead/ablate.sh table                             # those runs as a table
benchmarks/cross-engine/homestead/ablate.sh world                             # the engine alone: no clouds, no wind, no foliage
```

The Axcenity runs read the project copies the regression check makes (`target/bench-projects`; `axcenity-bench-check --only homestead` makes them). `run.py` cooks each copy (`axcenity-editor --cook`, so build the release editor too) before its first timed run: an uncooked copy draws every texture uncompressed, 7.0 GB of video memory in place of 2.9 (found 2026-11-28, when copies made by hand weren't cooked). Keep the benchmark's window visible and in front: a covered Wayland window is not given frames.

## Unity on Linux

Unity's editor opened the HDRP template with OpenGL on this machine (Fedora, RX 9070 XT, Mesa 26.2), and HDRP does not draw with OpenGL: every HDRP shader is "unsupported", and the editor's log says `Platform StandaloneLinux64 with graphics API OpenGLCore is not supported with HDRP`. The project names Vulkan, but with **Auto Graphics API for Linux** on the editor takes OpenGL all the same. Vulkan itself works (RADV). The fix is per project: Player settings > Other Settings, **Auto Graphics API for Linux** off, Vulkan the only entry (in `ProjectSettings.asset`, `m_Automatic: 0` under `LinuxStandaloneSupport`). `-force-vulkan` on the editor's command line does the same for one start.

## The Unreal Engine 5 port

Unreal Engine 5.9 (the Linux preview build, `~/Downloads/Linux_Unreal_Engine_5.9.0_preview-2`) rebuilds the scene from the **same dump as the Unity port** (its `Dump` folder, written 2026-11-25), so both ports draw the same items, meshes, levels of detail and textures. Nothing is placed by hand.

1. `unreal/prepare.py <dump>` writes the dump's `unreal/` folder: the items grouped into models as the Unity port groups them (161 models, 65,490 instances), each instance in Unreal's space, and the two terrains resampled to landscape sizes (components of 255 quads: Ground 1,025 samples to 1,021, ValleyFloor 513 to 511) with their heights in centimetres and a weight map a layer.
2. `unreal/setup.sh import` copies `unreal/` (the `.uproject`, `Source/`, `Config/`) into the project, builds the editor and runs it with `-HomesteadImport=<dump>`: the editor module `HomesteadUEEditor` (`HomesteadImport.cpp`) imports and saves `/Game/Homestead/Homestead` and quits. It runs in a rendering editor, not a commandlet, because the landscapes' edit layers are merged on the GPU. It takes under a minute.
3. `unreal/setup.sh package` cooks and packages the Shipping build into the project's `Build/` (`HomesteadUE-Linux-Shipping`, 2.4 GB). The installed engine has no Test configuration.

The project is not in the repository (`~/Projects/Unreal Projects/Desert Homestead UE`, 4 GB with its build).

**Space and units.** The engine is right-handed with Y up; Unreal is left-handed with Z up, in centimetres. The engine's (x, y, z) is Unreal's (-z, x, y) times 35 (a stud is 35 cm): ahead is ahead, right is right and up is up, so the picture is the engine's and not its mirror image, and each triangle keeps its order (the turn of the space and Unreal's other winding cancel). Texture coordinates are as they are (both put the image's top left at 0, 0); normal maps get their green turned (Unreal reads them DirectX's way up).

**What is the same as the Unity port**, item by item from the table above: the engine's meshes and simpler copies, BC7 textures with BC5 normal maps at full size (texture streaming off), the engine's level-of-detail rule (`AHomesteadWorld`: a simpler level below 30% and 12% of the screen's height, each model's LODs re-sized for the field of view in use so a plant drops its shadow at 35% of its cull distance), the cull distance (an instanced static mesh component a model, cast shadow and cull distance to 5%, fading over the last tenth), the sun's four 4,096 cascades to 300 studs with contact shadows, TAA, screen-space ambient occlusion, height fog with volumetric fog, volumetric clouds, bloom, vignette and grading, the camera's near plane (0.1 stud) and the tour's camera, lenses, bars and fades. Unreal picks each instance's level on the GPU by its box's half diagonal, which is the engine's own sphere (the meshes' boxes are made the unit box, or more where a mesh is larger).

**What is Unreal's own**: its renderer as an Unreal project of this scene would set it for the engine's Ultra without ray tracing or real-time GI: deferred, Lumen off (no dynamic GI), screen-space reflections (the engine has them since 2026-11-26; the Unity port has none), cascaded shadow maps (not virtual shadow maps), Nanite off for these meshes (they carry the engine's levels), the Sky Atmosphere with a real-time captured sky light, the engine's default volumetric cloud material, and Unreal's materials: a master material with switches for each map (`M_Homestead`), an instance a dump material, translucent leaves as Two Sided Foliage, and landscapes whose seven layers are mixed by weight.

**What differs, and which way it leans**: the same as for Unity, and

- **Wind**: Unreal's plants stand still too (no World Position Offset): its saving, as Unity's.
- **Draw calls and triangles** aren't counted: a Shipping build keeps no RHI statistics. The thread times (game, render, RHI) and the GPU's time are Unreal's own (`GGameThreadTime`, `GRenderThreadTime`, `GRHIThreadTime`, `RHIGetGPUFrameCycles`).
- **The look**: the exposure (EV 14.2), the sun (100,000 lux) and the sky light (2) were set by the stills' mean brightness against the engine's, as the Unity port's were. `-hs-set` changes them per run (`AHomesteadBench::Set`).
- **Load**: `load_ms` is from the process's start to the level's first frame.
- **The window**: asked for 2560 × 1440, Unreal's comes out 2560 × 1440 where GNOME gives Axcenity's and Unity's 2560 × 1405 (`--unity-size` is passed to Unreal too), so at that size Unreal draws 2.5% more pixels.

Found while porting: a directional light's turn set at import came back straight down from the saved level (the house's walls lit only by the sky), so the benchmark sets the sun from the dump's direction as play starts.

## The Godot 4 port

Godot 4.8 (the official Linux build, `~/Applications/godot-4.8/`), Forward+ on Vulkan, rebuilds the scene from the **same dump** as the other two ports. Nothing is placed by hand. The project is not in the repository (`~/Projects/Godot Projects/Desert Homestead Godot`, 2.5 GB exported); `godot/` has its scripts, settings and export preset.

1. `godot/setup.sh prepare` (`prepare.py`) writes the dump's `godot/` folder: the models grouped as the other ports group them (165 models, 65,494 instances in the 2026-12-22 dump), the meshes as Godot's arrays want them, each instance's place, turn, size, cull distance and sphere, and the terrains cut into chunks of 64 quads with their normals and weights.
2. `godot/setup.sh import` copies the settings and scripts into the project, stages the images with their import settings (`stage.py`), runs Godot's own import headless, then `import.gd` (also headless): a material a dump material, a mesh a model and level with a surface a piece, the terrains, the sun, the look and the scene (`homestead/Homestead.scn`).
3. `godot/setup.sh export` exports the release build (`Build/DesertHomesteadGodot.x86_64`, the Linux preset).

Every step runs Godot with `--headless` (its dummy renderer: no window, no GPU).

**Space and units.** Godot is right-handed with Y up, as the engine is, one unit a stud: nothing is turned over. Godot's front faces are clockwise and the engine's counter-clockwise, so `prepare.py` swaps each triangle's last two corners. Texture coordinates are as they are.

**What is the same**, item by item from the table above: the engine's meshes and its own simpler copies (Godot generates no mesh LODs for them), BC7 colour and mask maps and BC5 normal maps (Godot's RGTC) with mipmaps at full size, one spatial shader (`homestead.gdshaderinc`, a variant a combination of switches) reading the dump's mask map (red metalness, green occlusion, alpha smoothness), the normal map with its scale, emission, alpha scissor for cut-outs (shadows follow them), both faces for double-sided materials and backlight for the leaves; the terrains from the same heights and weights with their seven layers mixed by weight; the sun's 4 cascades in a 4,096 atlas to 300 studs, Ultra soft shadows (PCSS from the sun's angular size) and contact shadows; TAA, SSAO (High), SSR, height fog with volumetric fog (a 160 × 90 × 64 grid, as the engine's), glow, Filmic tone mapping, color adjustment; the camera's near plane, the tour's camera, lenses, bars and fades.

**Levels of detail**, `world.gd`: Godot shows an instance by its distance from the camera (`visibility_range_begin/end`), so the engine's sizes on screen (a simpler copy below 30%, 12% and 5% of the screen's height of the bounding sphere; nothing past the cull distance, fading over its last tenth; the shadow whole to 35% of it, then a copy without one) are turned into distances for the field of view in use, and turned again when the tour's lens changes. Copies are drawn as Godot draws many: a `MultiMeshInstance3D` a model, level and shadow, a chunk and a band of sizes, fading itself at each edge (5% of the edge's distance at a change of level). The engine decides for each copy and the port for each group, by the group's middle and its copies' mean radius, so a copy can switch early or late:

- A model's chunks are a quarter of its median cull distance a side (16 to 128 studs) and its copies are grouped by radius in steps of 1.25×: 14,650 groups in 72,393 nodes (50,905 shown at the tour's 36°), spawned in about a second.
- A copy's radius is within 16% of its group's mean (the engine's own hysteresis is 15%): half within 3.6%, 95% within 10%.
- A copy's distance from its group's middle, as a share of its cull distance: half within 6%, 95% within 15%, 99% within 21%; the worst is 49% (a copy with a much shorter cull distance than its model's median).

One group a model and chunk with no split by size (64 studs) was 46,107 nodes but put a third of the copies more than 20% off their size, and 2% of them more than 50%.

**What is Godot's own**: its PhysicalSkyMaterial, lit by the sun from the dump's direction and set to a clear desert blue (Rayleigh colour 0.17, 0.33, 0.95, Mie 0.004, turbidity 4, energy 1.35: the defaults read as a flat blue-grey beside the other engines' skies), with the sky lighting the scene (ambient light and reflections both from the sky, radiance 256), as a Godot project of this scene would, Godot's own SSAO, SSR and volumetric fog, and its shading (Burley diffuse, Schlick-GGX).

**What differs, and which way it leans**: as for Unity and Unreal (wind, sun rays and dust, scripts, the terrain's anti-tiling and height blend), and

- **Clouds**: Godot has no volumetric clouds, so the port draws none (its sky is clear in every view): Godot's saving, as wind is the other ports'.
- **Vignette**: Godot has none; the port draws the engine's (intensity 0.2, size 0.62) as a full-screen canvas shader, a few microseconds.
- **Point lights**: the dump's six are left out, as in the other ports.
- **Occlusion culling**: none (Godot's needs baked occluders); Unity's port has the GPU Resident Drawer's.
- **Counts**: draw calls, objects and triangles are Godot's own (`RenderingServer.get_rendering_info`); GPU and render-thread CPU times are `viewport_get_measured_render_time_gpu/cpu`.
- **The look**: the sun's energy (2.5, against the dump's 3.25 in the engine's units) and the exposure (0.5) are set by the stills' mean brightness against the engine's, as the other ports' were: on 2026-12-22 the six views came out at 0.95 to 1.08 times the engine's mean brightness (1.03 on average). Fog is Godot's exponential fog at the engine's density near the ground (0.00015) with volumetric fog at 0.0001. Its ground is lighter than the engine's (the engine's height blend and micro-shadowing aren't ported, as for Unity and Unreal). `--hs-set` changes these per run (`bench.gd`'s `set_look`).
- **The window**: borderless (Godot's libdecor title bar took two rows from the picture) and in mailbox mode: Godot's Wayland window on this machine has no vsync-off (immediate) mode, and asked for one it falls back to vsync on, capped at the display's rate. Mailbox is uncapped (the newest frame is shown at each refresh; no frame waits). The result's `vsync_mode` says which ran. A borderless window as large as its monitor is made the monitor's size, so give it a virtual monitor of exactly the size asked (`stills.py` does).

Run it with `run.py --engine godot` (or `all` for the four engines; `three` is the three before it). The player is run as `DesertHomesteadGodot.x86_64 --fixed-fps 60 --resolution WxH -- --hs-view x,y,z,pitch,yaw,fov` (or `--hs-tour 61`), and writes the same JSON fields as the other ports.

## Ray tracing

HDRP traces rays only with DirectX 12, so its ray traced effects need the Windows player, and that player must be built by the **Windows** editor. Unity's Linux editor builds a DirectX 12 player (`unity/setup.sh windows`, `HomesteadImport.BuildWindows`, into `Build-Windows/`), but leaves out every ray tracing shader: the `.raytrace` shaders come out empty and Lit's ray tracing passes aren't compiled (a known Unity issue). The findings are in results.md, "Ray tracing in both engines".

What's ready for a run from the Windows editor:

- `HomesteadImport.BuildWindows` allows ray tracing, screen-space shadows and screen-space reflections in the pipeline asset for that build only, sets DirectX 12 as the only API, and puts the asset back afterwards.
- `-hs-set rtshadows=4,rtao=2,rtreflections=1` turns on HDRP's traced sun shadows (rays a pixel), traced ambient occlusion (rays a pixel, to 1.5 units) and traced reflections (one ray, Performance mode, surfaces smoother than 0.5, to 800 units). They are set to the work the engine's High does, not to HDRP's High presets, which trace far more. The result's JSON gives `hdrp_ray_tracing` (whether HDRP's ray tracing was live) and `ray_traced`.
- `run.py --unity-player windows` runs that player through GE-Proton (`~/.local/share/proton-ge/GE-Proton11-14-x86_64`, `HOMESTEAD_PROTON` for another), whose vkd3d-proton turns DXR into Vulkan's ray tracing. It hasn't been run yet. Natively on Windows, run the player with the same arguments `unity_run` gives it.

The engine's side: `--graphics benchmarks/features/owner-rt-shadows-ao.json` (traced shadows and AO at High) or `owner-rt-all.json` (reflections too).

## Layout

- `dump/`: the program that writes what the engine draws.
- `export_terrain.py`: the terrains.
- `unity/Assets/Homestead/Editor/HomesteadImport.cs`: the importer and the player build. `Runtime/HomesteadWorld.cs` spawns the instances with the engine's level-of-detail rules, `HomesteadBench.cs` is the benchmark, `HomesteadCatalog.cs` what the importer hands them.
- `unity/setup.sh`: copies the scripts in and runs the editor headless (`windows`: the DirectX 12 player with ray tracing allowed).
- `unreal/`: the Unreal Engine 5 port: `prepare.py`, `setup.sh`, the project file and config, `Source/HomesteadUE` (the world and its level-of-detail rule, the benchmark, the tour's bars) and `Source/HomesteadUEEditor` (the importer).
- `godot/`: the Godot 4 port: `prepare.py`, `stage.py`, `setup.sh`, and `project/` (the settings, the export preset, `homestead/import.gd` the importer, `world.gd` the instances and their levels of detail, `bench.gd` the benchmark, the shaders).
- `run.py`, `collect.py`, `ablate.sh`: the runs (`--engine all` for the four), the tables, and one feature off at a time.
- `stills.py`: the six views in every engine at one size (untimed), a 2x2 grid a view and each picture's mean brightness against Axcenity's; Axcenity's through the project's `authoring/shot`, the ports' through their `--hs-shot` in a headless mutter each.
- `results.md`: the numbers and what follows from them.
