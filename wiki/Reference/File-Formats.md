---
title: File formats
type: reference
status: current
verified: 2026-11-11
verified_commit: 19c7179d
source: [crates/project/src/lib.rs, crates/project/src/world_file.rs, crates/project/src/packed.rs, crates/project/src/package.rs, crates/anim/src/files.rs, crates/save/src/lib.rs, crates/assets/src/cooked.rs, crates/assets/src/asset_id.rs]
docs: [docs/project/layout.md, docs/project/world.md, docs/project/animation-files.md, docs/project/export.md, docs/project/packages.md, docs/project/data-tables.md, docs/project/sequences.md, docs/architecture/saves.md, docs/rendering/models.md, docs/rendering/textures.md]
tags: [reference, file-formats]
---

# File formats

Every file the engine reads or writes, with its owner and where the full format is documented. Versioning rules: [Change a file format](../Guides/Recipes/Change-a-File-Format.md).

## Project files (committed)

| File | Holds | Owner | Version | Format doc |
|---|---|---|---|---|
| `axcenity.json` | Manifest: name, `format_version`, `engine` (`created_with`, `saved_with`), `version`, start level, loading screen, splash, developer console, `multiplayer` (`relay`, SH1), `steam` (`app_id`, `also_direct`, SH2) | `project` | `FORMAT_VERSION` 6 | `docs/project/world.md` |
| `world.json`, `levels/<name>.world.json` | Instances (services, Workspace) | `project::world_file` | project's | `docs/project/world.md`, `levels.md` |
| `scripts/**/*.server.lua`, `*.client.lua`, `*.module.lua` | Luau | `project`, `script` | — | `docs/scripting/client-server.md`, `modules.md` |
| `*.server.blocks.json`, `*.client.blocks.json` | Block scripts (+ Graph view layout) | `blocks-runtime` | — | `docs/project/world.md` |
| `ui/*.css`, `ui/*.uigraph.json` | Stylesheets; UI Event Graphs (format_version 1) | `ui`, `project::ui_graphs` | — | `docs/ui.md`, `docs/scripting/ui-graphs.md` |
| `input.json`, `strings.json`, `collision-groups.json` | Input map, string table, collision groups | `core`, `project` | optional files | `docs/project/layout.md` |
| `touch_controls.json` (project; and the player's own in the game's player data folder) | The game's on-screen touch controls; a player's moves, sizes and hidden controls by name | `core::touch`, `project`, `player` | optional files | `docs/touch-controls.md` |
| `assets/animations/**/*.anim.json`, `*.statemachine.json` | Clips, state machines | `anim` | `anim::files::FORMAT_VERSION` 2 (a transition's optional `blend_mode`, MM1, leaves the version alone) | `docs/project/animation-files.md` |
| `assets/mocap/*.xrtake` | Takes recorded from a headset: raw tracking frames and the take solved onto a rig (binary, JSON header) | `assets` (bytes), `xr` (raw rows, solving) | `assets::XR_TAKE_FORMAT` 1, raw layout `axcenity-xr-1` (`xr::frame::RAW_LAYOUT`) | `docs/project/animation-files.md` |
| `*.motionset.json` | Motion Sets (the clips motion matching picks from) | `anim` | `anim::motion_set::MOTION_SET_FORMAT` 1 | `docs/project/animation-files.md` |
| `.axcenity/imported/*.motiondb` | A Motion Set's database cache (binary, `AXMMDB` header, rebuilt when its sources' hash changes) | `anim` | `motion_db::cached::VERSION` 1 | `docs/project/animation-files.md` |
| `*.sequence.json` | Cutscene sequences. A camera cut's `transition` (`Dissolve`, `FadeThrough`) is optional and left out for a plain cut, so the format stayed 1; tracks may name the scene's properties (`ClockTime`, `Wetness`, `FocusDistance`…); the Environment track's keys (`environment`: a preset's name at a time, with an easing and a clock turn) are optional too and left out when there are none, so files from before it are written byte for byte as they were | `anim::sequence` | `SEQUENCE_FORMAT` 1 | `docs/project/sequences.md` |
| `assets/environments/<name>.environment.json` | Environment presets: values of Lighting, its Atmosphere, Clouds, Weather and ColorCorrectionEffect, and the Workspace's `GlobalWind`, by class and property name; a value left out isn't touched. A new optional file, so no project format change (ADR-0016) | `anim::environment` | `ENVIRONMENT_FORMAT` 1 | `docs/project/sequences.md` |
| `*.material.json` | Material files (values, maps, shader, graph) | `assets::material` | optional | `docs/rendering/models.md` |
| `*.texture.json` | Texture sets | `assets::texture_set` | — | `docs/editor/assets.md` |
| `*.prefab.json` | Prefabs, variants | `project::prefabs` | — | `docs/project/world.md` |
| `*.data.json` | Data tables | `assets::data_table` | — | `docs/project/data-tables.md` |
| `*.behaviortree.json`, `*.dialogue.json` | Behavior trees, dialogues | `nav`, `script` | — | `docs/architecture/navigation.md`, `docs/scripting/api-dialogue.md` |
| `*.meshedit.json` | Model Studio sidecar (modifiers, paint layers, sculpt masks) | `mesh_edit::sidecar` | — | `docs/editor/model-studio.md` |
| `<asset>.import.json` | Stable asset ID `ax://…`, import preset, the file it was converted from (`converted_from`, P7.2) | `assets::asset_id` | format_version 1 | `docs/editor/assets.md` |
| `import-presets.json` | Texture import presets and folders' presets (R12), model import presets (`model_presets`, P7.3) | `assets::import_presets`, `assets::model_presets` | format_version 1 | `docs/editor/assets.md`, `docs/editor/import.md` |
| `tests/**/*.spec.lua` | Game tests | `testing` | — | `docs/project/game-tests.md` |
| `objects/**/*.lua` | Scripts inside objects, named by a script node's `SourceFile` (G2); world, level and prefab files holding such nodes are written as format `2`, and those with a reference to one of several same-named siblings (`["Part", 2]`, R21.11) as `3` | `project` | — | `docs/project/world.md` |
| `build-profiles.json`; beside a built game `build-report.json`, `build-report.txt`, and for a Development build of a game on Steam `steam_appid.txt` | Build profiles (R13; not packed; `steam_app_id_file`, SH5); what a build put in the game and with what settings; the App ID that lets a development build start outside Steam | `project::build_profiles` | format_version 1 | `docs/project/export.md` |
| `CREDITS.txt` | Credits for assets fetched through the Depot | `toolbox::provenance` | — | `docs/research/asset-sources/` |
| `assets/probes/*` | Reflection-probe and light-probe bakes | `assets::probe`, `light_probes` | — | `docs/rendering/sky.md` |
| Terrain folders (`heights.png`, paint maps, optional `foliage.json`, `holes.png`, `water.png` and, since 2026-12-02, `grass-1-4.png` and `grass-5-8.png`: painted grass slots 1 to 8 as RGBA, written only when some grass is painted, ignored by older engines; since 2026-12-28 `grass-mown.png`, 8-bit greyscale, how far the grass is mown, written only when some is; since 2026-12-29 `grass-thinned.png`, 8-bit greyscale, how much of the grass was taken away by hand, written only when some is) | Terrain data; each painted instance's `lean` and `sink` are optional (left out at 0, so older files read the same); an instance's `shadow` is written only when false (2026-11-27, a ScatterRule's `CastShadow`), so older files read the same; a `foliage.json` keeps at most 32,768 instances, and one with more, or one that can't be read, loads anyway with a load problem saying what was left out (2026-11-26) | `terrain::files`, `project::terrain_files` | `GENERATOR_VERSION` for generators | `docs/terrain.md` |
| `presets/*.axscatter` | Scatter palettes: the Scatter pane's items (`prop:Crate`, `plant:Grass` or a model path) with weight, size range, collide, rotation, align to slope and sink, and the palette's density and spacing; since 2026-11-23 an item's optional `mask` (noise, slope, height, moisture) and the palette's optional `decal_density`, `decal_spacing` and `decals` (pictures with size, opacity and rotation ranges), each written only when set, and since 2026-11-27 an item's `shadow` written only when false, so a palette without them is the same bytes as before and older engines read newer files without them | `project::scatter_palettes` | `format` 1 | `docs/editor/scatter.md` |
| `assets/characters/` (`catalogue.json`, `<package>/*.base.json`, `<package>/items/*.item.json`, the packages' glTF files) | The project's character library, which applying a description resolves against (Character Studio overhaul CO3). `project::add_character_packages_for` copies there what the project's characters name from the library the engine ships beside the program (one family, the human base; nothing is built into the program since 2026-11-25), keeping files already present | `avatar` (`LIBRARY_FOLDER`), `project::character_library` | format_version 1 each | `docs/development/character-studio/architecture.md` §15 |

## Per-machine files (git-ignored `.axcenity/`)

| Path | Holds |
|---|---|
| `.axcenity/imported/textures/*.axtex` (incl. `embedded-<hash>.axtex`) | Cooked BC7/BC5 textures with mips |
| `.axcenity/imported/meshes/*.axlod` | Simplified LOD caches |
| `.axcenity/imported/models/*.axmodel`, `*-embedded.done` | Cooked whole models (a material's leaf flags byte: bit 0 hangs, bit 1 glossy leaf since 2026-11-27, so older caches read the same); embedded-copy notes |
| `.axcenity/asset-ids.json` | Remembered path → asset ID |
| `.axcenity/previous/<version>/` | Files kept by a format migration |
| `.axcenity/asset-check.json` | Ignored Asset Check findings |
| `.axcenity/asset-sources.json` | Where each Depot asset came from (provenance) |
| `.axcenity/history`, version history, undo | Editor state |
| `.axcenity/axcenity.d.luau` | Luau definitions for VS Code |

## Shipped and exchanged files

| File | Holds | Owner |
|---|---|---|
| `game.axgame` | Packed game: `AXCGAME\0`, version 2, entries with flags, mtime, lengths; zstd per entry when it saves ≥ 5% | `project::packed` |
| `*.axpkg` | Asset package (zip + manifest) | `project::package` |
| `*.character.json` | A character: base model, parameter values, worn items, material values (format 2; format 1, Character Studio CS2's `Look`, migrates on load). The workspace still writes format 1 until CO12. Since CO3 a description is applied at runtime and kept in the World as a `HumanoidDescription` whose `Data` is this text, so a saved `world.json` holds it, with the character's derived `MeshId`s (`file.glb#Objects#i<key>`: the base model's ID plus an identity key; the derived model itself is never on disk, `docs/project/assets.md`) and its `Mat_<material>_<value>` attributes | `avatar::Description`; `docs/development/character-studio/architecture.md` §5 |
| `*.base.json`, `*.item.json`, `catalogue.json` | A character library: base model manifests (parameters, regions, slots, sockets, materials, skeleton, face, and since ADR-0048 `material_maps`: the colour maps a material can draw, images beside the manifest), item manifests (garments, accessories, grooms) and the generated index; the repository's library is `assets/characters/`, and a project's is its own `assets/characters/` (format_version 1 each) | `avatar`; `architecture.md` §6–8, §15 |
| `pack.json` at the top of a character pack (a repository such as the Axcenity Wardrobe) | The pack's index, format `axcenity-character-pack` 1: name, version, licence, credit, `files_at` (what a file's address starts with) and each item with its ID, label, slot, bases, picture, catalogue entry and files (`path`, `bytes`, `sha256`). Character Studio's online wardrobe reads it and keeps a copy in its folder (`wardrobe/pack.json`, with `wardrobe/previews/` and `wardrobe/staging/`) | `toolbox::character_pack`; made by the pack's own `tools/build_pack.py` |

## Engine repository files

| File | Holds | Owner |
|---|---|---|
| `releases/unreleased/*`, `releases/history/<version>.toml` | Change entries and release records | `release` |
| `axcenity-release.json` (+ `.minisig`), `axcenity-history.json` | Published release manifest (signed) and public history | `release`, release workflow |
| Depot `metadata.db` (in the central asset directory) | SQLite record of downloaded assets, versioned schema | `toolbox::db` |

## Player data (never in the project)

| File | Holds | Owner |
|---|---|---|
| `slot-<n>.json`, `players/<UserId>.json`, `players/<UserId>/` | Save slots and per-player data | `save` (`SAVE_VERSION` 2) |
| `user-id.txt` | The install's random `UserId` | `save` |
| `player-key.p8` | The install's Ed25519 key (PKCS#8) that proves its `UserId` to secured servers | `net` (`identity.rs`) |
| `player-keys/<UserId>.key` | A server's record of the first key that proved each `UserId` (hex) | `net` (`identity.rs`) |
| `graphics.json` | The player's graphics settings | `player` |
| `logs/latest.log` | Player log and crash message | `player::logs` |

## Wire

The network protocol (`PROTOCOL_VERSION` 10): `Hello`/`Refused` as JSON, everything else postcard after a format byte. See [Networking](../Engine-Systems/Networking.md).
