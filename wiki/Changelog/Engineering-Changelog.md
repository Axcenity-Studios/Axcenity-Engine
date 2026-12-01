---
title: Engineering changelog
type: reference
status: current
verified: 2026-11-10
verified_commit: 19c7179d
tags: [history]
---

# Engineering changelog

Architecture-level changes, newest first. Not every commit: the ones that changed how the engine is built, how it performs, or a decision. Git history (`git log --first-parent origin/main`) and PR descriptions have the rest.

## 2026-12-01

- **Built games in one folder per system** (`editor/src/build_game.rs`, `Layout`): `<Game>/<OS>/` with `<Game>.exe` (the game's icon in its resources, through the new `editpe` dependency) or `<Game>`/`<Game>.app`, and a `data/` folder the player looks in first; reports in `<Game>/Build reports/<OS>/`. `docs/project/export.md`.
- **Build Game compiles its player from the source tree, in the background** (`editor/src/build_game/player.rs`, `job.rs`): a source-tree editor used to ship a stale `target/<profile>/axcenity-player` (games opened with no world); now `cargo build --release -p axcenity-player` runs first, and the whole build reports progress in a window with Cancel. `docs/project/export.md`.
- **The player is a library** (cross-platform expansion AXP1-C, Milestone 20 Phase 84's first step): `crates/player/src/main.rs` became `lib.rs` with `axcenity_player::run(Launch)`; the desktop program is a few lines that pass its command line. `Launch` can name the game (`Game::Folder`, `Game::File`, or `Game::Bytes` for an Android or iOS host reading it from the app's package) and hand over the event loop. Flags, logs and exit codes are unchanged (`docs/architecture/portability.md`, "The player as a library").
- **App folders in one place** (cross-platform expansion AXP1-B): the new `platform` crate (standard library only) answers where the data, cache and temp folders are: the same desktop paths as before (pinned by its tests), or what an Android or iOS host sets with `set_host_folders` before anything asks. `save::saves_folder` (saves, logs, player identity), `render::pipeline_cache::folder` and the player's unpack folder read it; `AXCENITY_SAVE_DIR` and `AXCENITY_PIPELINE_CACHE` still win (`docs/architecture/portability.md`, "Folders").
- **Compile gate for Android, iOS and ARM64 Linux** (cross-platform expansion AXP1-A): `scripts/check-targets.sh` / `check-targets.ps1` run `cargo check` of the player and server for five triples where a toolchain is installed, and always check two features: winit's `android-native-activity` (Android starts through NativeActivity, decision D3) and no Luau code generator on iOS (`luau-jit` moved from the workspace to `crates/script`, for every target but iOS; `script::chunks::set_native`). The five triples are in `.config/hakari.toml`. Desktop builds are unchanged (`docs/architecture/portability.md`, "Other targets").

## 2026-11-30

- **Placeable cameras**: Camera viewpoints are drawn in the editor as icons with their frustum and moved like free-standing lights; Look through and Move to view in Properties; `workspace.CurrentCamera = camera` (`Camera.Viewpoint`) looks through a Camera live, so tweening or keying it moves the game's view, with a Sequence's cut winning while it holds the camera (`docs/editor/transforms.md`, `docs/scripting/client-server.md`).
- **Negate takes MeshParts and unions**: a negated one is a NegateOperation with the model as its `MeshId`, drawn, collided and cut as it (`core::csg::uses_model`), keeping the MeshPart or union inside it to come back unchanged (`docs/architecture/solid-modeling.md`).
- **Play in a window** (Paul's request): the Play menu (a caret after Play) plays the game in the Scene View, a Window, Fullscreen or Windowed fullscreen, remembered between runs. Still the in-process Play of [ADR-0017](../Architecture/Architecture-Decisions/ADR-0017-Editor-Play-In-Process-On-A-Cloned-World.md): the viewport draws into an immediate egui viewport of its own, which the game hears keys and mouse from (`play/window.rs`, `app/game_window.rs`, `docs/architecture/play-mode.md`).
- **Weather and terrain blocks** (SC6): Looks gains set weather to *preset* (the Weather inspector's), change environment to … (environment presets), shape terrain (Raise, Lower, Smooth, Flatten) and edit terrain area (holes, water, paint, plants); each translates to the SC3/SC4 script calls and comes back from typed Lua (`docs/scripting/blocks.md`).
- **API examples for the newer systems** (SC5): 22 more API Reference examples (`script/src/definitions/examples.rs`): weather, clouds, atmosphere, terrain queries and edits, biomes, scatter rules, buildings, splines, faces, sequences, hosting, graphics settings, data layers and motion matching.
- **Weather from scripts** (SC4): `Weather:ApplyPreset(name, seconds?)`, `GetPresetNames` and `GetWeatherAt(position)`. The inspector's presets, what a Weather asks for (`WeatherTarget`) and the WeatherVolumes' reading (with `inside`, lighting.wgsl's blend) moved into `core::weather`, read by `scene`, `script` and the editor (`docs/rendering/weather.md`).
- **Default game menu** (Paul's request): the templates' `GameMenu` became a full kit (pause rail, Settings with Graphics/Sound/Chat/Controls/Interface pages bound to settings by row name, Players, Reset character, Leave with a confirm), in the Axcenity look. Engine support: `GuiService.MenuIsOpen` and `LeaveGame()`, `Enum:GetEnumItems()`, CSS `flex-shrink`, text placed by `padding`, unitless `0` (`docs/project/templates.md`).
- **HUD in the Axcenity look, chat input bar, display mode** (game menu PR 2): the engine's default hotbar, ability bar, leaderboard, chat, dialogue box, quest tracker and prompts share one set of defaults (`ui/src/hud_look.rs`, the game menu's colours: near-black panels, hairline edges, the Axcenity blue, Inter); the chat shows an input bar with a placeholder while typing (`TextChatService::input`, a new pseudo-element); the kit gets a top-left Menu button; `UserGameSettings.DisplayMode` (Windowed, Fullscreen, Borderless) is applied and kept by the player (`player/src/display.rs`, `display.json`), with a Graphics row shown only where `DisplayModeSupported`.
- **The game menu in every project** (game menu PR 3): Baseplate and Empty get the kit too (`Template::files` always includes `templates/shared/`; their worlds place the prefab), and the ribbon's UI ▸ Game Menu adds it to any project (`project::add_game_menu`, which keeps the project's own files; `app/game_menu_kit.rs`). `create_project` stays a plain baseplate for tools and tests.
- **Union takes MeshParts** (solid modeling): Union, Intersect, Negate cuts and scripts' `UnionAsync` combine any mix of Parts (Capsules too), MeshParts and unions. Meshes that aren't clean closed solids (holes, open sheets, crossing or nested shells) are classified by generalized winding numbers (`mesh_edit` `csg/open.rs`, `csg/winding.rs`); clean solids keep the exact BSP path. Part looks are read with Group as Mesh's code, so a MeshPart's textures (linked anywhere, embedded, normal maps, SurfaceAppearances) carry into the union (`docs/architecture/solid-modeling.md`).
- **Terrain edits from scripts** (SC3): `Terrain:Raise`, `Lower`, `Smooth`, `Flatten`, `PaintMaterial`, `ErasePaint`, `CutHole`, `FillHole`, `SetWater`, `RemoveWater`, `AddFoliage`, `RemoveFoliage` and `TerrainPath:Apply`, each one stamp of the Terrain Studio's brush; a server Script's edits reach every player as changed chunks (`net::terrain_sync`, `Message::TerrainPatch`, protocol 17), late joiners included (`docs/terrain.md`, `docs/architecture/networking.md`).
- **Terrain queries from scripts** (SC2): `Terrain:GetHeightAt`, `GetNormalAt`, `GetSlopeAt`, `IsHoleAt`, `GetMaterialAt`, `GetMaterialWeightsAt`, `GetBiomeAt`, `GetWaterLevelAt` and `IsUnderwater`, over the `terrain` crate's placement and material rules (`docs/terrain.md`).
- **Scripting coverage** (SC1, `docs/research/scripting-coverage.md`): an audit of what the editor controls against what scripts can reach (every Instance property already was; the gaps are actions such as terrain edits and weather presets); `UserGameSettings` gains every remaining `graphics.json` override (texture budget, ray tracing distance and shadow resolution, shadow LOD, screen-space reflections, camera reflection probe, dynamic resolution's scales).
- **Terrain macro variation** (realism pass RP4): TerrainLayer `MacroVariation` drifts each layer's colour and roughness in large patches (`docs/terrain.md`).
- **The camera's reflection probe** (realism pass RP5): a reflection probe that follows the camera, one 128² face of its cube drawn a frame inside the main renderer with the frame's own meshes, textures and pipelines (no second scene), reflected wherever no baked probe's box is; on at Ultra (`camera_reflection_probe`, `docs/rendering/sky.md`).

- **Rain, snow and footprints under trees and at edges**: the weather's sky rays pass through plants' crowns (`RayHit::plant`), so the ground under trees gets some rain, thin patchy snow, fewer drops and drips from the leaves; partial snow and wetness lie in ragged patches instead of an even grey coat; rain thins across a WeatherVolume's `BlendDistance`; a foot prints only while it bears weight, where it was planted, and terrain corners sink only where the ground is trodden (`docs/rendering/weather.md`).

- **Snow among plants and winter ground**: snow drifts against tree trunks (the plant's foot from `RayHit::plant` stands in the drift field), settles between grass blades and round stems up to the snow's surface (`snow_among_blades`, ground height from the weather field), lies in patches of real depth where only a share reaches (`snow_patch_depth`, `snow_ground_lift`), and the bare ground between them on terrain is dark mud and dead leaves (`docs/rendering/weather.md`).
- **Right-drag no longer grabs parts; Escape cancels a viewport drag**: egui keeps a mouse button "down" when its let-go is lost (the window losing focus mid-press), and `drag_started_by(Primary)` then fired for a right-drag too, so looking around carried the part under the mouse until the next click. A part is now grabbed only from a left press the viewport saw with no other button held (`Viewport::track_left_press`); losing the focus lets a drag go; Escape takes a drag's open undo step back (`History::cancel_open`) (`docs/editor/transforms.md`).
- **Editor start screens**: Animation, Material, Sequencer, Model Studio, Behavior Tree, Dialogue, Data Table, Effect and Character Studio show what they can open (found in the place and project), what was edited there lately and New buttons while nothing is open; the UI Designer reopens the ScreenGui designed last (kit `opener.rs`, `app/openers.rs`; `docs/editor/shell.md`).
- **SCSS-style nesting in stylesheets, and the UI Designer's CSS stays out of the way**: `parse_stylesheet` reads nested rules (`&:hover`, `&::thumb`, descendants) as the flat rules they stand for, and states and parts the designer writes go nested in the element's `#Id` rule, as s&box writes them. A stylesheet tab opened by an edit now stays behind the tab in front (`Layout::sync_scripts`), so picking a look or changing a style no longer pops the CSS over the designer; the toolbar's **CSS** button and Ctrl+Shift+C show it (`docs/ui.md`).

- **Rain that stands in the ground's hollows**: the weather field carries how deep each cell's ground lies below its surroundings (`hollow_depths`, packed with the snow bank), so on terrain puddles fill real hollows from the deepest, murky with silt, rough in patches and strewn with bits of leaf, with mud round them, and soaked ground is no longer one sheet of glass; rain runs down trunks under crowns (`stemflow`); the Storm preset's clouds are darker (`docs/rendering/weather.md`).

- **Tracks and footprints that look trodden**: prints' outlines crumble, their depth varies along a groove, their floors are lumpy with loose clumps, their rims are higher and lumpy, each step sinks its own depth, and a boot's print carries its sole's heading into the weather field's channel 3 so the shaders draw a tread (`docs/rendering/weather.md`).

## 2026-11-29

- **Specular occlusion and specular anti-aliasing** (realism pass RP3): Lagarde's specular occlusion in place of multiplying reflections by AO; roughness widened by the normals' spread (Kaplanyan, Toksvig) (`docs/rendering/reflections.md`).
- **Ray traced GI relit from kept rays** (RP2 of the realism pass, `docs/rendering/ray-tracing.md`): a quarter of each batch of probes is traced (those moved in or never traced first) and what each ray found is kept on the GPU per probe (`LightProbes::cache_slot`, world cells wrapped round each camera grid so nothing is copied as it moves); the rest are relit from that with no rays, the sun by the shadow maps where they reach. A last compute pass writes the batch over the probes' places. Lamps are kept apart by what their shadows depend on, so a flickering lamp keeps its rays and a moving one lights without shadows until it stands still.
- **Video memory by kind** (realism pass RP11, first part): `RenderStats::targets` splits the render targets' bytes by what they're for; the Profiler, the console's `fps full` and the player's bench report show it (`docs/rendering/performance.md`).

- **Distance haze** (realism pass RP6): an Atmosphere's air fades far surfaces into the sky's own horizon colors by direction, blue lost most; Atmosphere `AerialPerspective` (`docs/rendering/fog.md`).

## 2026-11-27

- **Whole-engine QA audit** (branch `qa-audit`, record in `docs/research/qa-audit/`): fixes from runtime testing, among them Close Project no longer waits forever for its thumbnail, Asset Check no longer reports a new project's animation clips as broken models, images and sounds are checked before import, a damaged editor settings file is kept and reported, and the New Project location can be typed. Findings QA-001 to QA-024.

## 2026-11-14

- **Showcase feature benchmark**: `axcenity-test --make-showcase` builds a benchmark scene from the owner's Overgrown Carriage (plus shadow-casting lamps, terrain water, clouds, sun rays, fixed camera views), the player's `--graphics <file>` holds a run to a settings file (including hardware ray tracing), and `benchmarks/baselines.json` runs it through every preset and each ray traced effect, with crowd, streaming and 8-player runs added. No numbers recorded yet. See [Benchmarking](../Performance/Benchmarking.md).

## 2026-11-11

- **Team Create** design approved (#134, ADR-0020), TC1 sync core: the `collab` crate (#140). TC2 editor sync through the World's edit journal (#150). TC3 network and identity (Ed25519 device keys, single-use invite links, WebSocket over TLS 1.3 to a pinned certificate, #154). TC4 roster, presence and the Team Create panel (#156, #160). TC5 files: saves by SHA-256 with compare-and-swap, uploads and fetches in 1 MiB pieces, document locks, mirror folders with conflict copies (#168), then the editor side: the host serves its project folder, a joiner's folder opens as the project, read-only tabs others are editing, imports as one step (wire format 2, handshake protocol 4, #169). Then every document tab locks while edited (block scripts, UI Event Graphs, behavior trees, dialogues, data tables, materials), what a teammate saves is read again (`strings.json`, `input.json`, UI graphs too), and the start screen gets Join… (#170). TC6 reliability, part one: the host journals a snapshot and every accepted transaction in `.axcenity/teamcreate` (a fresh snapshot every 30 s), a hosting editor that crashes gets the session's World back when the project opens, others' edits count as changes to save for the host, and members are held to 32 MiB a message and 1,000 messages a second. TC6 part two: host epochs (a member never resumes from a restarted host's log, and re-sends its edits with IDs from its new block), a fix for a restarted editor's first edits being dropped, members' recovery files and the Recovered Changes window, read-only copies when the host ends the session, following a member's camera, and Settings > Team Create (wire format 3, protocol 5, #180). TC7: the self-hosted `axcenity-collab` server (`crates/collab-server`) hosts a project folder exactly as the hosting editor does, saves every 30 s, recovers a crashed run from the journal, prints an Owner invite on its first start and takes admin commands (members, invites, roles, save, quit) on its terminal.
- **M12** wgpu 30, egui 0.36, egui_dock 0.21, glyphon 0.12 (#104). **Project format 5** (#129). **Updater** and **Version Explorer** (#124, #118). **G5 UI prefabs** (#122), **G7 memory breakdown** (#125, #126), **G8 audio roll-off and occlusion** (#128), G2 on players' devices (#117). rapier patched in `vendor/` so Ice and Rubber stacks stand (#121). MCP steps 4–6 (#116, #119, #123, #127, #130).
- **G2 scripts inside objects** (#91 design, #111 format, loading and runtime, #112/#115 editor support, #114 asset references, Asset Check, packages, Build Game).
- **G3 physics render interpolation** (#110). **Physics step part 1** (#84), **own thread pool** (#86, fixed by #93), **render planning pool** (#88), **contact recycle 0.1 studs** (#99).
- **G1 Toolbox** (#90, #92, #96, #107): `toolbox` crate, ambientCG/Poly Haven/Openverse, central asset directory, CLI, Python and Blender providers.
- **MCP toolkit** (#97 design, #102, #103, #106, #108, #109): `mcp` crate, `axcenity-editor --mcp`.
- **Release system** Phases 3–4 (#98, #105, #113): one version source (`0.2.0-alpha.1`), `release` crate, `axcenity-release`, tag-only signed draft releases; policy: Actions for release tags only.
- **L7 gameplay crate** (#68, #72, #77, #82, #85). **L2 references by asset ID** (#78). **L1 measured** recorded (#87).
- **Design system Phases 2–5** (#71, #73, #74, #79); **universal search** (#76); recent projects grid (#75).
- **Farmhouse startup closed** (#67, #69, baselines #70). **XB10k cross-engine benchmark** (#80, #94), **engine comparison** (#95), **gap analysis and G roadmap** (#89). Rendering investigations (#83, #100). macOS Build Game signing (#81). Repository made public; `SECURITY.md` added.

## 2026-11-10

- **PR #65** Cook textures embedded in models in place, one shared copy per image per project (Farmhouse first frame 2.9 → 1.9 s, GPU textures 947 → 311 MB).
- **PR #66** Editor design system Phase 1: finished tokens (graphs follow the theme, radius tokens, one overlay palette, changed-value mark, graph zoom).
- **PR #64** Windows performance baselines and `axcenity-bench-check`; **PR #62** package and Build Game checks per OS without CI (`scripts/check-packages.py`); **PR #63** editor design-system audit (DS1–DS27, V1–V26).
- **PR #61** M9: `.axgame` v2 (zstd per entry, mtimes, threaded unpack).
- **PR #59** L4 first measurement → kept query bounds; L1 measured and parked. **PR #58** L3 part 1: `safeenv`, read-only libraries, `--!native`.
- **PRs #45–#57** L2 import pipeline: cooked BC7 textures, shipped in builds, LOD cache, asset IDs, cooked models, orphan cleanup, cook on change, BC5 normal maps.
- **PRs #31–#56** Usability pass U1–U20 (Animation, Properties, Explorer, Terrain Studio, UI Designer, Block editor, Model Studio).
- **PR #37** M14 UI layout cache. **PR #34** M7 postcard wire and motion revisions (protocol 10). **PR #32** M13 navmesh worker. **PR #25** M3 physics sync + rapier `parallel`. **PR #23** M4 retained draw items. **PRs #22, #26, #27, #29** M6 script hot paths. **PR #21** kept MeshPart hulls, no mouse ray without ClickDetectors. **PRs #18–#19** M5 assets off the lock, non-blocking draws. **PR #17** M2 class and tag index. **PRs #15, #16, #20, #24** M1 shared frame schedule (`sim` crate).
- **PR #28** Development policy: CI off on purpose, desktop first, determinism not required, native `vector` on hold, internet hosting deferred.
- **PR #14** Engine modernization report and roadmap (I/M/L).
- Engineering wiki created (this vault).

## 2026-11-09

- **PRs #4–#13** Tier 1: I2 Instance table keys, I1 measure first (S10k, `--bench`, spans), I3/I5/I6 pins and profiles, I4 cheap `with_world`, I11 player preload, I10 `notify` watcher, I8 shared MeshPart meshes, I9 `descendants_iter`/Fx, I7 navmesh from anchored ground, M8 server without GPU/audio.
- `3f2fc05` Threaded draw planning, cut-out depth fill, alternating shadow cascades. `556b72b` Leaf crowns and gentler real-time GI in heavy scenes.

## 2026-10-17 → 2026-11-08 (plans v1, v2, v3, unified, graphics)

| Dates | Work |
|---|---|
| 2026-10-17 | v1 plan: workspace, player window, parts, the Instance arena, PBR from the first frame |
| 2026-10-17 → 10-20 | v1 phases: editor shell, Play and Stop (Phase 12), deferred change events (Phase 16), Lua 5.4 runtime |
| 2026-10-20 | v2 plan: characters, navigation, saves, editor-only tools |
| 2026-10-22 | v3 plan: graphs, console, one clip format (project format 3) |
| 2026-10-25 | **Luau replaces Lua 5.4** ("Luau Tooling"); unified plan of the remaining v2/v3 work |
| 2026-10-26 → 10-29 | Graphics plan Phases 1–38: settings and presets, AA, AO, culling, LOD, GPU skinning, environment maps, probes, real-time GI, material editor, surface shaders, material graphs, atmosphere, fog, clouds, weather, wind, water, toon, outlines, grading, volumes, lens, TAA, GPU particles, profiler, debug views |
| 2026-10-29 → 11-08 | Unified Phases 34–80: physics depth, gameplay kit, levels, prefabs, CSG, sequencer, audio buses, game tests, plugins, Model Studio (55–62), networking (63–67), templates, command palette, developer console, version history, splines, decals, abilities, dialogue and quests, animation layers, runtime IK, world streaming |
| 2026-11-08 | Painted forests: foliage groups, distance bands, translucent leaves; blueprint parts; any Luau as blocks and graphs |
