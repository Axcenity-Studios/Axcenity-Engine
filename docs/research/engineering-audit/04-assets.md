# 04 — Assets, content creation and import pipeline

Agent 04. Scope: `crates/assets`, `cook`, `convert`, `project` (asset side), `toolbox`, `mesh_edit` import paths, packaging side of `release`/`project::packed`, docs and wiki on the asset pipeline, L2, R12, G12, M5, M9, P7/ADR-0027. Repo at `6044416` (2026-11-30), read only. All paths relative to the repo root.

## Summary

The asset pipeline is one of Axcenity's strongest areas, and much of what Unity and Unreal call "production asset management" already exists. It has stable 128-bit IDs in committed `*.import.json` sidecars (`ax://…`). Editor renames rewrite every reference as one undoable step. Files moved outside the editor are detected. Asset Check lists problems and offers fixes, and it also finds unused and duplicate files. Texture and model import presets exist. BC7/BC5 cooking with offline mips runs in the background. Cooked models are tied to the loader's source hash. M5 loads assets without holding the lock. USD is converted on import, `.axpkg` packages follow dependencies, and licence provenance is tracked. Loading never panics on a bad file. The design is coherent and well documented.

The weaknesses are reliability at the edges and scale. Almost every whole-project operation (Assets panel rescan, Asset Check, duplicate detection, Unused, the ID index, cook passes) walks or reads the whole `assets/` tree, often on the UI thread, with no persistent index. Nothing has been measured above a few hundred assets.

**Top 3 problems:**
1. **EA04-01.** Export Package silently leaves out every asset referenced by `ax://` ID, which is how the editor writes references by default.
2. **EA04-02/04/05.** Duplicate detection can use unbounded memory, Asset Check blocks the UI thread, and the Assets panel rescans every 2 s on the UI thread. Large projects will hitch or run out of memory.
3. **EA04-03.** Licence and attribution provenance is stored in `.axcenity/`, which is gitignored and left out of backups, so a cloned project ships `CREDITS.txt` without those entries.

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Stable asset IDs and sidecars | 2 | `crates/assets/src/asset_id.rs`, `references.rs` | Solid for binary assets. JSON assets (materials, prefabs, clips) have no IDs; first-time IDs are random per machine |
| References by ID, resolve and cache | 3 | `crates/assets/src/references.rs:134-221` | Works. The whole index is dropped and re-read synchronously on any sidecar change |
| Rename or Move with reference rewrite | 1 | `crates/project/src/asset_refs.rs:190-330`, `crates/editor/src/app/asset_refs.rs:88-185` | One undo step; sidecar moves with the file; scripts, blocks, JSON and levels are rewritten |
| Find References and Unused | 2 | `crates/project/src/asset_refs.rs:106-186`, `786-850` | Misses CSS `url()` and scatter palettes; synchronous whole-project walk |
| Moved-outside-editor detection | 2 | `crates/assets/src/asset_id.rs:393-413`, `crates/project/src/asset_fix.rs:212-221` | Works only when the sidecar moved too |
| Asset Check (validation) | 3 | `crates/project/src/validate.rs`, `crates/editor/src/app/asset_fixes.rs:77-87` | Good finding kinds and fixes. Runs on the UI thread and parses every model from source; no content-quality rules |
| Duplicate detection | 3 | `crates/project/src/duplicates.rs:42-91` | Holds whole files in memory per size bucket |
| Texture import presets | 1 | `crates/assets/src/import_presets.rs`, `crates/cook/src/lib.rs:67-90` | Per-file sidecar or per-folder rules; changing a preset recooks |
| Model import presets (P7.3) | 1 | `crates/assets/src/model_presets.rs` | Bring-in, weld, scale, up axis, anchored, collision |
| Reimport / update from source | 6 | none (sidecar holds only `uid`, `preset`, `converted_from`, `asset_id.rs:128-140`) | Import dialog choices are not stored per asset |
| Texture cooking (BC7/BC5, mips) | 2 | `crates/cook/src/lib.rs`, `crates/assets/src/cooked.rs` | Correct and fast to load. Box-filtered mips in gamma space; caches keyed by path; full pass on every change |
| Cooked models and LOD cache | 2 | `crates/assets/src/model/cooked_model.rs`, `lod_cache.rs` | Correct invalidation (build hash). Cooked only when a model happens to load; Build Game doesn't cook them |
| Cache cleanup | 1 | `crates/assets/src/orphaned.rs` | Removes orphans, and half-written files after an hour |
| Async loading (M5) | 1 | `crates/assets/src/loading.rs` | Lock released while decoding, tickets, 4–8 workers |
| Live reload of changed files | 1 | `crates/assets/src/reload.rs`, `crates/editor/src/app/files/watch.rs:81-105` | Keeps the last good version (docs say models aren't watched: outdated) |
| File watcher | 2 | `crates/project/src/watch.rs` | notify plus a stat-diff of the whole tree on each event and every 5 s |
| glTF / FBX / OBJ importers | 2 | `crates/assets/src/model.rs`, `model/fbx.rs` | Broad PBR, rigs and takes. Vertex colours not drawn; no Draco/meshopt/KTX2 |
| USD conversion (ADR-0027) | 1 | `crates/convert/src/` | Editor only, converts to `.glb`; UsdSkel later (P7.6) |
| Texture packs and sets (#339 work) | 1 | `crates/assets/src/texture_pack.rs`, `texture_set.rs` | Organize moves maps with their references and IDs |
| Character asset folders (#432 work) | 1 | `crates/project/src/character_library.rs`, `crates/toolbox/src/character_pack.rs` | Library outside the binaries (ADR-0050) |
| Audio import | 6 | `crates/assets/src/import.rs:136-141`, `crates/audio/src/lib.rs:1099-1123` | Copy only; no settings; whole file decoded to PCM on first play |
| Toolbox, provenance, licences | 3 | `crates/toolbox/src/provenance.rs`, `crates/repo/src/repository.rs:118-128` | Strong design; the project snapshot sits in a folder that never travels |
| Asset packages (`.axpkg`) | 3 | `crates/project/src/package.rs` | Good dependency closure; broken for ID references |
| Build packaging (`.axgame`, G12, M9) | 2 | `crates/project/src/packed.rs`, `crates/editor/src/build_game.rs:322-324` | Cooked-only textures. Ships all of `assets/`, model sources and cooked models only when present (route to #575) |
| Asset Browser listing and thumbnails | 3 | `crates/editor/src/asset_browser.rs:68,715-779`, `asset_browser/scan.rs`, `asset_browser/thumbnails.rs` | Walks the folder on the UI thread every 2 s; no thumbnail disk cache; no model thumbnails |
| CPU asset cache eviction | 6 | `crates/assets/src/lib.rs` (no eviction; only `derived.rs:14` caps derived models) | Grows for the whole session |
| Large-project behavior | 6 (unmeasured) | `docs/benchmarks.md` (no asset-count benchmarks) | No 10k-asset test project or numbers |

## Findings

### EA04-01 — Export Package leaves out every asset referenced by `ax://` ID
- **Status:** 3
- **Evidence:** The editor writes references by ID by default: `crates/editor/src/app/files/pickers.rs:8-17` (`reference_to`), used for model drops (`crates/editor/src/app/files/import.rs:790`), sounds and images (`crates/editor/src/app/assets.rs:289,296,368,392`) and Properties pickers (`crates/editor/src/app/edits.rs:270-277`). Package dependency collection does not resolve IDs:
  - `world_needs` pushes the raw string (`crates/project/src/package.rs:272-280`).
  - `check_path` refuses it, since `safe_path` rejects `:` (`crates/assets/src/lib.rs:1246-1248`, `crates/project/src/package.rs:296-307`).
  - The file is then listed under `missing` (`crates/project/src/package.rs:189-194`).
  - `string_prop` does not resolve IDs (`crates/project/src/validate.rs:1080-1085`).
  - Sidecars travel only by accident, when a model has a folder of its own (`package.rs:258-262`).
  - Package tests contain no `ax://` reference (`grep ax:// crates/project/src/package/tests.rs` gives nothing).
- **Impact:** Export Package on a placed object (a prefab with a MeshPart, Sound or Decal) makes a package without its model, sound or image; the Console shows them as "missing". In the importing project, ID references don't resolve even when the file comes in, because the sidecar with that ID is not carried. This breaks R12's "asset migration between projects" for any content made since L2.
- **Recommendation:**
  - In `package_contents`, resolve `ax://` references with `read_asset_index(folder)` before `check_path`, and package each found file's sidecar beside it.
  - On import, keep incoming sidecars. Under Keep both, give a renamed copy a new ID and rewrite the package JSON's `ax://` strings for it (the same pass that rewrites paths).
- **Acceptance:**
  - New test: export a prefab whose MeshPart `MeshId` and Sound `SoundId` are `ax://` references. `Contents::missing` is empty, and the package holds both files and both `.import.json` sidecars.
  - Importing into an empty project then shows Asset Check with 0 findings, and `Assets::model_blocking` on the ID succeeds.
  - Keep both on a clash gives the copy a different ID, and the rewritten prefab names it.
- **Priority / size:** P1 / S
- **Extends:** R12 (packages, "asset migration between projects")
- **Compares:** Unity `.unitypackage` carries `.meta` GUIDs, so references survive the move.

### EA04-02 — Duplicate detection holds whole files in memory per size bucket
- **Status:** 3
- **Evidence:** `crates/project/src/duplicates.rs:62-77` keeps the full bytes of every distinct file in a same-size bucket (`groups: Vec<(u64, Vec<u8>, Vec<String>)>`). It runs on every Asset Check (`crates/project/src/validate.rs:276,296-298`), which runs on the UI thread (`crates/editor/src/app/asset_fixes.rs:82`) and before every Build Game (`docs/project/export.md`).
- **Impact:** Uncompressed TGA, BMP and WAV files of the same dimensions or length have identical sizes. 200 distinct 2048² 32-bit TGAs is about 3.2 GB held at once, and 4K TGA marketplace packs exceed RAM. Every same-size file is also re-read in full on every check.
- **Recommendation:**
  - Hash each candidate with `axcenity_assets::content_hash` in a streaming pass, keeping only `(hash, path)`.
  - Compare bytes in streamed chunks only for equal hashes.
  - Cache hashes by `(len, mtime)` in `.axcenity/` so an unchanged file is never re-read.
- **Acceptance:**
  - Peak resident memory of `find_duplicates` on 200 × 16 MB distinct same-size files is < 64 MB above baseline (measured in a test with a counting allocator, or by RSS in a bench).
  - A second run with nothing changed reads 0 file bodies.
  - Existing duplicate tests pass.
- **Priority / size:** P1 / S
- **Extends:** R12 (duplicate detection, #260)
- **Compares:** Unreal's Asset Audit and Unity both rely on cached hashes, never on whole-file buffers.

### EA04-03 — Licence and attribution provenance is stored where it never travels
- **Status:** 3
- **Evidence:**
  - The provenance snapshot is `.axcenity/asset-sources.json` (`crates/toolbox/src/provenance.rs:1-9,28`).
  - The `.gitignore` written for linked projects ignores all of `.axcenity/` (`crates/repo/src/repository.rs:118-128`).
  - Back Up Project skips `.axcenity/` (`crates/project/src/backup.rs:46-48,106-108`).
  - Build Game's credits read the snapshot (`crates/editor/src/build_game.rs:244`).
  - The roadmap's own acceptance criterion says "Asset source and license information survive project relocation" (`docs/research/competitive-development-roadmap.md` §4.4), and `docs/research/engine-gap-analysis.md:350` says the snapshot carries them "with the project".
- **Impact:** Suppose a teammate clones the repo or restores a backup and has no `metadata.db` entries. `CREDITS.txt` then lacks CC-BY and other attribution lines for Openverse or Poly Haven assets. That is a licence-compliance risk, and nothing warns about it. The same placement problem affects the Asset Check ignore list (`crates/project/src/asset_fix.rs:27`, `.axcenity/asset-check.json`), so teams can't share "ignored" decisions.
- **Recommendation:**
  - Move the snapshot to a committed project file (for example `asset-sources.json` at the project root, or `credits/`). Keep reading the old path once as a migration.
  - Do the same for the ignore list.
  - Have Asset Check report a Toolbox-installed file (one with an `ax://` ID in a known provenance format) that has no provenance record.
- **Acceptance:**
  - Test: install a Toolbox asset, `git clone` the linked project into a fresh folder with an empty `metadata.db`, and run Build Game. `CREDITS.txt` contains the asset's attribution line.
  - Back Up Project's zip contains the provenance file.
- **Priority / size:** P1 / S
- **Extends:** 4.4 / G1 (Toolbox; "project-level attribution snapshots")
- **Compares:** Unity and Unreal leave licence tracking to the user; Axcenity's tracking is better but needs to persist.

### EA04-04 — Asset Check blocks the UI thread and reparses every model from source
- **Status:** 3
- **Evidence:**
  - `refresh_asset_check` runs synchronously (`crates/editor/src/app/asset_fixes.rs:77-87`): `check_assets_in_level` + `list_project_files` + `moved_assets` (which reads every sidecar, `crates/assets/src/asset_id.rs:393-413`).
  - Models are loaded with `load_models(&bytes, base, format, …)` (`crates/project/src/validate.rs:1142-1150`), whose `InProject` is `None` (`crates/assets/src/model.rs:1181-1192`). That skips cooked models and cooked textures (`model.rs:1241-1248`), so every texture of every referenced model is decoded.
  - The check runs again after each fix and before each Build Game.
- **Impact:** On a project with hundreds of models and 4K textures, one check is seconds to minutes of a frozen editor, repeated per fix click. Large projects will avoid the tool.
- **Recommendation:**
  - Run the scan on a worker thread with a progress line, as the cook thread already does.
  - Check models through a `Pick`-aware call that uses cooked models and cooked textures (a `load_models_in` with `InProject`), or only parse headers and object names when a current cooked model exists.
  - Cache per-file results keyed by `SourceStamp`.
- **Acceptance:**
  - The editor frame time stays < 33 ms (the viewport bar's measured rate) during Asset Check on the `pbr` and Abandoned Farmhouse samples.
  - A second Asset Check with nothing changed takes < 10% of the first (benchmark recorded in `docs/benchmarks.md`).
  - Findings are identical to today's on the sample projects (snapshot test).
- **Priority / size:** P1 / M
- **Extends:** R12 (Asset Check) and R13; Build Game's pre-check goes to the #575 thread
- **Compares:** Unreal's Data Validation and Map Check run with progress and use the asset registry rather than reparsing sources.

### EA04-05 — Assets panel walks `assets/` and the global library on the UI thread every 2 s
- **Status:** 3
- **Evidence:**
  - `RESCAN = 2 s` (`crates/editor/src/asset_browser.rs:68`).
  - `rescan_if_due` calls `scan(folder)` and `scan(library)` from `entries()` and similar functions during drawing (`asset_browser.rs:545-549,715-779`). It also re-reads the Toolbox snapshot and walks custom folders (`scan_custom_folders`, `786-800`), and `forget_missing` stats each thumbnail.
  - `scan` keeps texture-set images with an `O(images × sets)` retain (`crates/editor/src/asset_browser/scan.rs:103-130`).
  - A background watcher already exists and reports exactly which files changed (`crates/project/src/watch.rs:1-18`; `file_changed` → `refresh`, `asset_browser.rs:539-543`), so the timer is redundant.
- **Impact:** For 10k files, a cold `read_dir` walk on Windows NTFS is commonly 50–300 ms. Spent every 2 s on the frame thread, that is a periodic hitch while the panel is open. It grows with the user's global library, which is shared across projects.
- **Recommendation:** Drop the periodic walk when the watcher is live. Do one walk at open (on a thread), then apply watcher deltas (`file_changed`, plus a delete/add list). Keep the 2 s poll only where `Watcher` fell back to polling. Move `scan` off the UI thread.
- **Acceptance:**
  - With a synthetic 10k-file project (see EA04-22), an idle editor with the Assets panel open spends < 1 ms per frame in `rescan_if_due` (`AXCENITY_FRAME_LOG`), and the wake log (`AXCENITY_WAKE_LOG=3`) shows no periodic wake from the panel.
  - A file copied into `assets/` by another program appears within 1 s.
- **Priority / size:** P1 / M
- **Extends:** NEW (editor perf; inform the PI thread)
- **Compares:** Unity's AssetDatabase and Unreal's AssetRegistry are incremental, event-driven indexes; neither rescans on a timer.

### EA04-06 — Every watched change triggers a full-project cook pass
- **Status:** 3
- **Evidence:**
  - `cook_again()` carries no paths (`crates/editor/src/cooking.rs:80-83`). Each pass runs `give_asset_ids`, which walks every file and reads every sidecar (`crates/assets/src/asset_id.rs:309-360`).
  - It then runs `cook_project` over every texture (`crates/cook/src/lib.rs:462-498`). Per texture that is a sidecar read via the preset lookup (`crates/assets/src/import_presets.rs:222`), a cooked header read (`crates/assets/src/cooked.rs:376-401`) and a source image header read (`cooked.rs:403-406`).
  - Then every model's embedded note, then a sweep of the cache folders (`crates/assets/src/orphaned.rs`).
  - It is triggered for any texture, model, sound, font or sky change (`crates/editor/src/app/files/watch.rs:99-105`).
- **Impact:** Saving one PNG repeatedly from an image editor costs about 4 file operations × every asset per save. At 10k assets that is ~40k file operations per save on the background thread, competing with asset loading for I/O.
- **Recommendation:** Pass the changed paths to the cooker (`cook_again(paths)`), cook only those, and give only new files IDs. Keep the full pass for project open, for `import-presets.json` changes and for the CLI. Batch the orphan sweep to open and close, or run it when a delete is seen.
- **Acceptance:** With a 10k-texture project, the pass after saving one texture opens ≤ 10 files (counted in a test with a counting FS wrapper or an `strace`-style bench) and finishes in < 2× that texture's own cook time. Today's cooking tests pass.
- **Priority / size:** P2 / M
- **Extends:** L2
- **Compares:** Unity reimports only the changed asset and its dependents.

### EA04-07 — The ID index is dropped and re-read synchronously on any sidecar change
- **Status:** 3
- **Evidence:**
  - `forget_asset_ids` clears both the index and the resolved-reference cache (`crates/assets/src/references.rs:198-206`). The editor calls it whenever the watcher sees a sidecar or any package or rename write (`crates/editor/src/app/files/watch.rs:84`, `crates/editor/src/app/files/packages.rs:260-266`).
  - The next `resolve` of any `ax://` reference then calls `read_asset_index`, which walks `assets/` and reads every sidecar (`references.rs:208-221`, `68-78`) on whichever thread asks first, typically drawing or the loading workers.
- **Impact:** Importing one file into a 10k-asset project causes a pause of 10k small file reads (hundreds of ms on Windows) the next time a part draws.
- **Recommendation:** Update the index incrementally. For a changed sidecar path, read just that file and patch `index` and `resolved` (insert, move or remove). Keep the full read for project open, on a worker thread.
- **Acceptance:** A test counts sidecar reads: after one sidecar is written and the watcher handled, resolving any ID performs ≤ 1 sidecar read. An editor frame after an import into a 10k-asset synthetic project stays < 33 ms.
- **Priority / size:** P2 / S
- **Extends:** L2 (stable IDs)
- **Compares:** Unity's GUID map updates per asset.

### EA04-08 — The cooked stamp is never refreshed after a hash match, so mtime-only changes cost a full read every time
- **Status:** 3
- **Evidence:**
  - `is_current` accepts a cooked copy when the length matches and either the mtime matches or a full read of the source hashes the same (`crates/assets/src/cooked.rs:416-431`). Nothing rewrites the stamp's `modified` afterwards (no writer besides `write_cooked`; `grep restamp` finds nothing).
  - `is_as_planned` → `cooked_header` → `is_current` runs on every cook pass (`crates/cook/src/lib.rs:353-370`), and `read_cooked` runs on every load. Cooked models and the LOD cache use the same check (`crates/assets/src/model/cooked_model.rs:57-58,89-90`).
- **Impact:** After `git checkout other-branch && git checkout -`, a sync tool touching files, or extracting a zip, every affected texture and model source is read and hashed in full on every cook pass and every load, permanently. The docs give about 650 ms for a 4K JPEG (`docs/rendering/textures.md:15`).
- **Recommendation:** When the hash matches but the mtime differs, rewrite the header's `modified` word in place: a 24-byte write at a fixed offset, through `write_whole` or a positioned write.
- **Acceptance:** Test: cook a texture, change only its mtime, call `read_cooked` twice. The second call does not read the source (a counting test hook), and the header's `modified` equals the new mtime. The same holds for `.axmodel` and `.axlod`.
- **Priority / size:** P2 / S
- **Extends:** L2
- **Compares:** Unity's import pipeline re-stamps file hashes in its artifact database.

### EA04-09 — Caches are keyed by path, so rename, move and Organize recook everything moved
- **Status:** 2
- **Evidence:**
  - Cooked file names are `<name>-<hash of project path>` (`crates/assets/src/cooked.rs:207-222`), as are LOD and model caches (`crates/assets/src/model/stamped.rs:21-26`).
  - Rename or Move moves the file and its sidecar but not the cache (`crates/editor/src/app/asset_refs.rs:141-185`). The orphan sweep then deletes the old copies (`docs/rendering/textures.md:16`).
  - Organize texture packs moves every loose map (`crates/editor/src/app/asset_refs.rs:189`).
- **Impact:** Reorganizing a folder of 300 4K maps recooks about 300 BC7 textures (seconds each with ISPC "very fast"), re-simplifies LODs and reparses models, though nothing changed.
- **Recommendation:**
  - Short term (S): in `make_move_plan`, also rename `cooked_path`, the LOD cache and model cache files from the old stem to the new one. Their stamps stay valid because a rename keeps mtime and length.
  - Longer term: key the texture cache by `(content hash, preset, encoder version)`. That makes renames free and makes a shared cache possible later (see Deliberately not recommended).
- **Acceptance:** Test: cook a texture, Rename or Move it in the editor, run `cook_project`. `report.cooked == 0` and `report.current == 1`. A moved model's next `model_blocking` reads its `.axmodel` (no parse).
- **Priority / size:** P2 / S (move) or M (content key)
- **Extends:** L2, R12 (Rename or Move)
- **Compares:** Unity's artifact cache is keyed by GUID plus importer hash, so a rename doesn't reimport.

### EA04-10 — Build Game doesn't cook models; cooked models ship only when present
- **Status:** 2
- **Evidence:**
  - Build Game blocks to cook textures only (`crates/editor/src/build_game.rs:322-324`).
  - It ships `cooked_models(root, name)`, meaning whatever current `.axmodel` exists (`crates/project/src/packed.rs:484-487`, `crates/assets/src/model/cooked_model.rs:115-117`).
  - A model is cooked only when it happens to be loaded in the editor, and only for that pick. It is never cooked if it loaded with any warning (`cooked_model.rs:1-14,136-138`).
  - Every engine update invalidates all cooked models (`cooked_model.rs:39-42`).
- **Impact:** A built game parses FBX and glTF at runtime for any model in a level not opened since the last engine update, any model spawned only by scripts, and any model with a harmless warning. L2's stated goal, "no runtime FBX parse in shipped games" (`docs/research/engine-modernization-report.md:603`), is not guaranteed, and the outcome depends on the developer's editing history.
- **Recommendation:**
  - In Build Game, cook every referenced model and pick (references from `walk`, plus every model file under `assets/` for script-loaded ones), with progress.
  - Allow cooking models that have only texture warnings.
  - List "models shipped uncooked" in `build-report.json`.
- **Acceptance:** A test builds a project with a never-opened level holding an FBX MeshPart. The `.axgame` contains its `.axmodel`, and `build-report.json` reports 0 uncooked models. The player's first load of that model performs no FBX parse (probe or timing < 25 ms for Walking.fbx; today 178 ms, `docs/rendering/models.md:32`).
- **Priority / size:** P1 / M
- **Extends:** L2 / G12. **Route to the #575 thread** for the Build Game side.
- **Compares:** Unreal cooks every referenced package; Godot imports everything at import time.

### EA04-11 — Reference tracking misses CSS `url()`, scatter palettes and other project JSON
- **Status:** 2
- **Evidence:**
  - `json_refs` reads only `*.material.json` and `*.texture.json` under `assets/` (`crates/project/src/asset_refs.rs:786-790`).
  - `script_refs` reads Lua and block scripts only (`asset_refs.rs:811-860`).
  - Stylesheets name pictures with `url(path)` (`crates/ui/src/css.rs:528-550`), and scatter palettes in `presets/*.axscatter` name models and decal pictures by path (`crates/project/src/scatter_palettes.rs:1-14`). Neither is walked.
  - `unused_assets` relies on the same walk (`asset_refs.rs:140-186`).
- **Impact:** Renaming a texture used by a stylesheet or scatter palette breaks it silently. The Unused chip lists such files as unused (it never deletes, but users act on it). Asset Check doesn't report the broken `url()` either.
- **Recommendation:**
  - Add stylesheets (parse `url(…)` tokens), `.axscatter` and `.axworld` presets, UI graphs, sequences, dialogues and behaviour trees to `walk_written`. Each needs a `RefPlace` the rename can rewrite (JSON whole-string rewrite already exists, `rewrite_json`).
  - Add a test that enumerates every file kind the project writes and fails if one with string paths isn't walked.
- **Acceptance:**
  - Tests: a texture named only in a `.css` `url()` and a model named only in an `.axscatter` each appear in `find_references`, are absent from `unused_assets`, and are rewritten by `plan_rename`.
  - A reflection test lists the project file kinds and the walker covering each.
- **Priority / size:** P2 / M
- **Extends:** R12 (unified Phase 70 references)
- **Compares:** Unreal's Reference Viewer covers every package type through the asset registry.

### EA04-12 — Project JSON assets (materials, prefabs, clips, state machines) have no IDs
- **Status:** 2
- **Evidence:** `takes_asset_id` excludes "the project's own JSON files (materials, prefabs, clips, tables)" (`crates/assets/src/asset_id.rs:152-166`). Prefab links name a path (`crates/project/src/asset_refs.rs:52`, `RefPlace::PrefabLink`). `moved_assets` only knows sidecar-carrying files (`asset_id.rs:393-413`).
- **Impact:** A material, prefab or clip renamed in the OS, in git or in another tool breaks every reference, and Asset Check can suggest only a same-name file. This is the asset class teams rename most often.
- **Recommendation:** Give JSON assets an embedded `"uid"` field (no sidecar; one file stays one file in git). Read it in `id_files` and `asset_ids`, and let `resolve` accept these IDs. Keep writing paths where the format already does, as was done for binary assets, and extend `moved_assets` to these IDs.
- **Acceptance:** Test: rename `assets/materials/Rust.material.json` on disk (outside the editor). Asset Check shows the moved suggestion pointing at the new path, and accepting it leaves 0 findings. A world written with the material's ID loads unchanged after the rename.
- **Priority / size:** P2 / L
- **Extends:** L2 / R12
- **Compares:** Unity gives every asset, including materials and prefabs, a GUID; Unreal uses redirectors.

### EA04-13 — A file moved without its sidecar silently gets a new ID; orphaned sidecars aren't reported
- **Status:** 2
- **Evidence:**
  - `give_asset_ids` writes a fresh ID for any file without a sidecar (`crates/assets/src/asset_id.rs:339-355`).
  - `id_files` lists only existing asset files, so a sidecar whose file is gone is never seen (`asset_id.rs:266-293`).
  - Asset Check's only message is "names the asset ID …, which no file in the project has (its sidecar may be gone)" (`crates/project/src/validate.rs:724`), with no suggestion. `moved_suggestion` needs the ID to be somewhere (`crates/project/src/asset_fix.rs:212-221`).
- **Impact:** OS file managers, `git mv`, Blender re-exports and many sync tools move or rename the asset but not its `.import.json`. Every reference by ID then breaks, with no path back.
- **Recommendation:**
  - Before giving a new ID, check orphaned sidecars: if an orphaned sidecar's file used to have the same content hash (record `hash` and `len` in the sidecar or in the known-IDs file), adopt its ID and move the sidecar.
  - Add an Asset Check finding "Orphaned sidecar" with fixes "Attach to …" and "Delete".
- **Acceptance:** Test: rename `ship.glb` on disk without its sidecar, then run a cook pass. `ship2.glb` gets the old ID, an ID reference to it resolves, and Asset Check is clean. A sidecar with no file and no hash match shows as one Orphaned sidecar finding.
- **Priority / size:** P2 / S–M
- **Extends:** R12
- **Compares:** Unity's `.meta` orphan warnings; Unreal's redirector fix-up.

### EA04-14 — First-time IDs are random per machine, so two teammates can mint different IDs
- **Status:** 4
- **Evidence:** `AssetId::new` is random (`crates/assets/src/asset_id.rs:47-66`) and is minted by `give_asset_ids` on project open (`asset_id.rs:309-360`, `crates/editor/src/cooking.rs:86-91`). The known-IDs file is per machine (`asset_id.rs:31`, `.axcenity/` gitignored per `crates/repo/src/repository.rs:118-128`).
- **Impact:** A file committed without a sidecar (added by a script, a CI step, or a teammate who never opened the project) gets a different ID on each machine that opens it. That produces add/add git conflicts on the sidecar, and on the losing side, ID references written meanwhile break. This is the classic Unity `.meta` conflict.
- **Recommendation:** Derive the first ID deterministically from the project-relative path, for example an FNV/xxh3 128-bit hash of `"axcenity-asset-id:" + path`. Every machine then mints the same ID for the same unsidecar'd file. Later moves keep it as today.
- **Acceptance:** Test: two copies of a project with the same new file and no sidecar each run `give_asset_ids`; the resulting sidecars are byte-identical. Duplicate-ID handling tests still pass.
- **Priority / size:** P3 / S
- **Extends:** NEW (L2 follow-up)
- **Compares:** Unity mints random GUIDs and the conflicts are a known pain point; Axcenity can avoid it.

### EA04-15 — No reimport or "update from source" with the settings used at import
- **Status:** 6
- **Evidence:**
  - The sidecar holds only `uid`, `preset` (texture) and `converted_from` (`crates/assets/src/asset_id.rs:128-140`).
  - The Import dialog's choices (objects ticked, Bring in as, map overrides, clips table, model preset) are not saved. The last model preset is remembered per machine only (`crates/assets/src/model_presets.rs:17-18`).
  - No reimport or update-from-source command exists (`grep -ri reimport crates/` finds nothing in code).
  - The editor's own usability research recommends storing import settings next to the asset so they diff and reimport the same way (`docs/research/usability/engine-conventions.md:193`).
  - ADR-0027 says "Re-importing replaces it" for USD (`wiki/Architecture/Architecture-Decisions/ADR-0027-Convert-New-Model-Formats-To-glTF-On-Import.md:45`), but there is no flow for that.
- **Impact:** An artist updating a model exported outside the project (Blender, Maya, a USD stage) must re-import as a new copy and repoint everything, or copy over the file by hand. A USD source can't be re-converted in place. Clip splits made in the dialog must be redone.
- **Recommendation:**
  - Write the dialog's choices (and the absolute or relative source path the file came from) into the copy's sidecar as `import_settings`.
  - Add **Reimport** (same settings, same destination; files rewritten as one undo step, IDs kept) and **Reimport from…** (pick a new source) to the model tile's menu.
  - For USD, re-run `convert` from the recorded source.
- **Acceptance:**
  - Test: import `noodle.fbx` with 2 clips split from one take, change the source file, then Reimport. The project's `.fbx` is replaced, its ID is unchanged, the same 2 clip files are rewritten with the new frames, and Asset Check is clean.
  - The sidecar diff shows only the settings JSON.
- **Priority / size:** P2 / M–L
- **Extends:** NEW (P7 follow-up; L2)
- **Compares:** Unity `.meta` import settings with Reimport; Unreal Interchange reimport with saved pipelines; Godot's `.import` and Reimport.

### EA04-16 — Case-mismatched references pass on Windows and fail on Linux
- **Status:** 6
- **Evidence:**
  - Paths are used as written (`crates/assets/src/lib.rs:1246-1257`, `safe_path`). Existence checks are plain `join(...).exists()` or `is_file()` (for example `crates/assets/src/asset_id.rs:252`).
  - Asset Check has no case check; its only lowercase comparisons are of extensions (`crates/project/src/validate.rs:225-228,1171`).
  - The cooked cache hashes the lowercased path (`crates/assets/src/cooked.rs:221`), so the wrong case even finds the cooked copy on Windows.
- **Impact:** A world or script that names `assets/Textures/Wood.png` for `assets/textures/wood.png` works in the Windows editor and fails in the Linux player, the Linux server or a build. Desktop first means Windows and Linux (brief), so this is a shipped-game bug class.
- **Recommendation:** In Asset Check, compare each found reference with the on-disk spelling (walk names, compare case-sensitively). Report "Wrong letter case" with a Use fix that writes the exact spelling. Optionally make `Assets::resolve` warn once in the editor.
- **Acceptance:** Test (on any OS, using `list_project_files`): a MeshPart naming `assets/Models/Box.glb` for `assets/models/box.glb` yields one finding, and its fix rewrites it to the exact spelling. On Linux, the player then loads it.
- **Priority / size:** P1 / S
- **Extends:** NEW (tell the AXP thread)
- **Compares:** Unreal's cook warns on case mismatch; Unity normalizes through the AssetDatabase.

### EA04-17 — Importer coverage gaps: vertex colours not drawn, compressed glTF refused, emissive strength ignored
- **Status:** 2
- **Evidence:**
  - glTF `COLOR_0` is read (`crates/assets/src/model.rs:283-287,2060-2064`), but the draw list hands it to the renderer only as foliage data when the material says so (`crates/scene/src/draw_list.rs:950-957`). FBX colours are not read (`crates/assets/src/model/fbx.rs:923`, `colors: Vec::new()`).
  - Only `KHR_texture_transform` and `extras` are enabled on `gltf` (`Cargo.toml:114`). Sheen and anisotropy are parsed from raw JSON (`model.rs:775-798`). There is no `KHR_draco_mesh_compression`, `EXT_meshopt_compression`, `KHR_texture_basisu` or `KHR_materials_emissive_strength`; the wiki lists vertex colours and emissive strength as "Not read" (`wiki/Asset-Pipeline/Importers.md:37`).
- **Impact:** Low-poly and voxel packs (MagicaVoxel exports, vertex-painted Blender assets) import untextured grey. Many downloadable `.glb` files (Sketchfab, gltf-transform output) use Draco or meshopt and are refused. HDR emissive glows import dim.
- **Recommendation:**
  - Draw `COLOR_0` as an albedo multiply when the material has no `foliage_data`, gated by a per-material flag so tinted foliage stays as it is. Read FBX vertex colours via `ufbx` `vertex_color`.
  - Read `KHR_materials_emissive_strength` from raw JSON as sheen is (into `ModelMaterial`).
  - For Draco and meshopt: decode at import (editor-only, the ADR-0027 pattern, into a plain `.glb` in `convert`) rather than in the player.
- **Acceptance:**
  - Tests: a glTF with per-vertex red/green colours draws those colours (render snapshot).
  - An FBX with vertex colours loads them (`primitive.colors.len() == positions`).
  - Khronos sample `EmissiveStrengthTest` loads with strength > 1.
  - A Draco-compressed `.glb` imports through the dialog and its decoded copy loads in the player.
- **Priority / size:** P2 / M
- **Extends:** NEW (P7 importer coverage; rendering agent for the shader side)
- **Compares:** Unity, Unreal and Godot all draw vertex colours and accept Draco and meshopt glTF (Godot natively, Unity through glTFast).

### EA04-18 — Audio has no import settings; sounds are decoded whole on the host thread at first play
- **Status:** 6
- **Evidence:**
  - Import only copies (`crates/assets/src/import.rs:132-141`).
  - `sound_data` reads and fully decodes to `StaticSoundData` the first time a sound plays (`crates/audio/src/lib.rs:1099-1123`), from `GameAudio`'s per-frame sync. There is no streaming path (`grep -i streaming crates/audio/src` finds no use).
  - The sidecar has no audio settings (`crates/assets/src/asset_id.rs:128-140`).
- **Impact:** The first play of a 3-minute MP3 decodes on the frame (a visible hitch) and holds roughly 60–115 MB of PCM (stereo f32 at 44.1–48 kHz). Ambience and music libraries multiply this.
- **Recommendation:**
  - Add an audio preset to the same `import-presets.json` mechanism: `load: "decode" | "stream"` with `stream` chosen automatically above about 10 s; `preload: bool`.
  - Stream with kira's `StreamingSoundData` for `stream`.
  - Decode `preload` sounds on the asset workers (`request`) before Play's first frame.
- **Acceptance:**
  - A 3-minute music file plays with no frame over 33 ms at its first play (frame log).
  - Process memory rises by < 5 MB for it (versus ~60 MB+ today).
  - The preset round-trips through the sidecar.
- **Priority / size:** P2 / M
- **Extends:** 4.5 (audio improvements); coordinate with the audio specialist
- **Compares:** Unity AudioClip import settings (Decompress on Load, Compressed in Memory, Streaming); Unreal Sound Wave streaming.

### EA04-19 — Thumbnails: no disk cache, full-resolution decodes every session, no model thumbnails
- **Status:** 2
- **Evidence:** Thumbnails are decoded from sources on 3 background threads and kept in memory only (`crates/editor/src/asset_browser/thumbnails.rs:1-3,13,28-36`; no disk write in the file). Models, prefabs and sounds show icons (`docs/editor/assets.md:5`).
- **Impact:** Each session decodes every visible 4K–8K map again (seconds of CPU per scroll through a big Textures category). Models, which are the most-browsed assets, can't be recognized by sight; the Object Viewer exists but isn't used for tiles.
- **Recommendation:**
  - Cache 192-px thumbnails as PNG or QOI in `.axcenity/thumbnails/` keyed by `SourceStamp`.
  - Decode from the cooked copy's mip nearest to 192 px instead of the source (a BC7 CPU decoder already exists: `crates/assets/src/cooked.rs:458`).
  - Render model and prefab thumbnails once with the Object Viewer's renderer on a worker and cache them the same way.
- **Acceptance:**
  - Second open of a project with 1,000 4K textures shows all Textures thumbnails within 2 s, with 0 source decodes (counted).
  - Model tiles show a rendered thumbnail.
  - A changed file gets a new thumbnail within 2 s of the watcher event.
- **Priority / size:** P2 / M
- **Extends:** NEW (Assets panel)
- **Compares:** Unity and Unreal cache rendered thumbnails for every asset type.

### EA04-20 — Mips are box-filtered in gamma space; normal-map mips are not renormalized
- **Status:** 3
- **Evidence:** `crates/cook/src/lib.rs:268-293` averages sRGB bytes directly. The renderer's twin admits "Averaging the sRGB values rather than linear light is slightly off" (`crates/render/src/renderer/gpu.rs:1486-1488`). BC5 normal maps are averaged as encoded RG with no renormalization (same function; `format_for` picks BC5 at `cook/src/lib.rs:56`).
- **Impact:** Distant high-contrast detail (text, grates, foliage edges) darkens and normal-mapped surfaces lose glossiness consistency at distance (specular aliasing). It is a visible quality gap compared with Unity and Unreal defaults.
- **Recommendation:** In `cook` only, average colour maps in linear light (a sRGB→linear LUT, average, then back) and renormalize decoded normals per mip. The ADR wants the RGBA path and the cooked path to match. The cooked path is the shipped one, so either update `gpu.rs` `half_size` to match (cheap on the CPU path) or document the difference.
- **Acceptance:**
  - Test: a 2×2 black/white checker's 1×1 mip is 188 ± 1 (linear mean) rather than 128.
  - A normal-map mip test: every texel's reconstructed normal has length 1 ± 0.01.
  - Both paths produce equal mips (the existing equality test is updated).
- **Priority / size:** P3 / S
- **Extends:** L2 (and RP texture quality)
- **Compares:** Unity and Unreal generate gamma-correct mips by default for sRGB textures.

### EA04-21 — CPU asset caches never evict
- **Status:** 6
- **Evidence:** `Assets` keeps every loaded model, texture (including cooked BC levels in `Image`) and sound for its lifetime (`crates/assets/src/lib.rs:853-889`: only explicit `forget` and `forget_failures`). The only cap is for derived models (`crates/assets/src/derived.rs:14-16`). `memory.rs` reports usage but doesn't bound it (`crates/assets/src/memory.rs:1-30`). The GPU side has budgets and eviction (`docs/research/performance-initiative/matrix.md:132`); the CPU side has none.
- **Impact:** Level switching (`levels.rs`) and the streaming world grow CPU memory until the session ends. A long editor session browsing many models in the Object Viewer does the same.
- **Recommendation:** Add an LRU over entries whose `Arc` strong count is 1 (nothing draws them) with a byte budget, for example 25% of system RAM through `perf-report`'s `Machine`, and drop cooked BC levels from `Image` once uploaded when the renderer holds the GPU copy.
- **Acceptance:** A streaming-world bench (PI-8 `streaming`) walking across the map keeps the asset caches under the budget (G7 memory panel numbers), with no reload hitch above 33 ms for revisited areas.
- **Priority / size:** P2 / M
- **Extends:** PI thread (memory; G7 memory breakdown)
- **Compares:** Unreal's asset streaming and GC; Unity's `Resources.UnloadUnusedAssets` and Addressables release.

### EA04-22 — No large-project benchmark for the asset pipeline
- **Status:** 6
- **Evidence:**
  - Benchmarks cover scenes (S10k, PI-8 stress) and per-file cook and load times (`docs/benchmarks.md:494-531`). None measure the asset count: open time, ID pass, Assets panel, Asset Check, Find References or Unused at 1k, 10k or 50k files (`grep` on `docs/research/performance-initiative/*.md` finds none).
  - `unused_assets` checks every asset against every script text (`crates/project/src/asset_refs.rs:170-185`), O(assets × script bytes), synchronously on click (`crates/editor/src/app/chrome/panes.rs:432`, `crates/editor/src/app/asset_refs.rs:78-84`).
- **Impact:** Every finding above about scale is predicted from code, not measured. Regressions will not be caught.
- **Recommendation:** Add `axcenity-test --make-asset-stress <folder> --assets 1000|10000|50000` (a mix of small PNGs, `.glb` files, sounds, materials, prefabs and scripts with paths). Add a `--bench-assets` mode that times project open (to first frame), a `give_asset_ids` pass, a cook pass with nothing to do, the Assets panel first listing, Asset Check, Find References and Unused. Record results in `docs/benchmarks.md`.
- **Acceptance:**
  - The generator and bench exist, and numbers are recorded for 1k and 10k on Paul's PC and the container.
  - Initial targets: 10k assets, no-op cook pass < 1 s; Unused < 500 ms; Find References < 300 ms; Asset Check < 10 s off the UI thread.
- **Priority / size:** P1 / S–M
- **Extends:** PI-8 (stress scenes) and PI baselines
- **Compares:** Unreal and Unity both publish asset registry and AssetDatabase scaling guidance for 100k-asset projects.

### EA04-23 — No project-defined content validation rules
- **Status:** 2
- **Evidence:** Asset Check finds integrity problems only: missing, invalid, import failure, broken dependency, unused, duplicate (`crates/project/src/validate.rs:50-66`). The Performance Advisor works on frame stats in Play, not on files (`crates/editor-advisor/src/rules.rs:28-29,145-170`). Plugins can post-process imports (`plugin.AssetImported`, `ModelImported`; `docs/research/import-formats-and-plugins.md:13,85`), so rules are possible but not declarative.
- **Impact:** Teams can't enforce "no texture over 2048 in `assets/props`", "normal maps must be named `_N`", "props under 20k triangles" or "every Toolbox asset has a licence" before a build.
- **Recommendation:** Add `"rules"` to `import-presets.json` (per folder glob: `max_texture_size`, `max_triangles`, `name_pattern`, `require_licence`). Add a new `FindingKind::RuleBroken` in Asset Check (off-thread per EA04-04), and let a build profile's "stop on problems" include it.
- **Acceptance:** Test: a folder rule `max_texture_size: 2048` reports a 4096² PNG in that folder and not one elsewhere. A build profile set to stop refuses the build.
- **Priority / size:** P3 / M
- **Extends:** R12 ("Asset validation", "Mesh optimization profiles")
- **Compares:** Unreal Data Validation (`UEditorValidatorBase`); Unity AssetPostprocessor and Presets.

### EA04-24 — No "what does this asset use" view (dependencies), only "who uses it"
- **Status:** 2
- **Evidence:** `find_references` gives referencers (`crates/project/src/asset_refs.rs:106-121`). Dependency closure already exists as `package_contents` and `needs` (`crates/project/src/package.rs:146-262`) but is used only for export.
- **Impact:** Before deleting, moving or sharing a prefab, users can't see what it pulls in or how big that is.
- **Recommendation:** Add **Show dependencies** to tile and Explorer menus. It lists `package_contents(folder, [path], [])` with sizes and a total, in the References window. Once EA04-01 is fixed, the same code covers IDs.
- **Acceptance:** The `character` sample's prefab shows its model, textures, clips and state machine with a byte total equal to the `.axpkg` export's uncompressed size.
- **Priority / size:** P3 / S
- **Extends:** R12 ("asset dependency tracking")
- **Compares:** Unreal's Reference Viewer (both directions plus Size Map); Unity's "Select Dependencies".

### EA04-25 — Build packaging ships all of `assets/` and model sources (route to #575)
- **Status:** 2
- **Evidence:**
  - Runtime files are every file under the runtime folders, minus editing sidecars (`crates/project/src/packed.rs:551-570`), with no reference pruning.
  - Model sources ship even when a cooked model exists (`wiki/Architecture/Architecture-Decisions/ADR-0008-Desktop-Texture-Cooking.md`, "Model sources still ship").
  - `is_current` requires the source to validate cooked models (`crates/assets/src/model/cooked_model.rs:57-58`).
  - `.axgame` is unpacked at launch (no read in place, `docs/research/competitive-development-roadmap.md:72`).
- **Impact:** Games carry unused downloads and both source and cooked models; QA-024 measured 136.5 MB for a one-part game (`docs/research/qa-audit/findings.md:30`).
- **Recommendation (for #575):**
  - An optional "Leave out unused assets" build-profile switch driven by `unused_assets` plus an always-include list for script-loaded folders.
  - Cooked-only models with the same `COOKED_ONLY_FILE` mechanism as textures, once EA04-10 guarantees every model is cooked.
- **Acceptance:** On the Baseplate template, a Release build with both switches is smaller by at least the unused character-library share QA-024 identified, and `axcenity-test` passes on the built game.
- **Priority / size:** P2 / M
- **Extends:** G12 / M9 / R13. **Route to the #575 thread.**
- **Compares:** Unreal cooks only referenced content plus "always cook" folders; Unity ships only scenes' dependencies plus Resources and Addressables.

## Outdated docs

| Doc | Says | Code does |
|---|---|---|
| `docs/project/assets.md:15` | "Model files aren't checked for changes while the editor runs; they're read again when the project is opened." | The watcher reloads models live (`crates/assets/src/reload.rs:1-11`, `crates/editor/src/app/files/watch.rs:81-98`) |
| `docs/editor/import.md:48` | "Model files aren't watched: a changed model shows after opening the project again." | Same as above |
| `docs/rendering/textures.md:16` ("When") | "editing the file makes its copy out of date, and the next open cooks it again" | The cooker runs again on every watched change (`crates/editor/src/cooking.rs:80-83`); the same doc's later bullet ("While the project is open") says so, so the page contradicts itself |
| `wiki/Asset-Pipeline/Cooking.md:56` | "A built game ships each texture twice (source and cooked copy)… Dropping sources… would about halve it" | G12 cooked-only builds drop texture sources (`crates/project/src/packed.rs:157`, `PackOptions::cooked_only`; roadmap line 72) |
| `wiki/Architecture/Architecture-Decisions/ADR-0008-Desktop-Texture-Cooking.md:33` | "Stable asset IDs live in committed sidecars; references still name paths." | References are written by ID by default (`crates/editor/src/app/files/pickers.rs:8-17`); paths are still accepted |
| `docs/research/competitive-development-roadmap.md:379` and `:1079` | R12: "Left for later: mesh presets"; matrix "Import presets… Done (textures, #262)" | Model presets shipped in P7.3, #374 (`crates/assets/src/model_presets.rs`); only LOD-at-import settings are still missing |
| `docs/research/engine-gap-analysis.md:350` and roadmap §4.4 | The `.axcenity/asset-sources.json` snapshot carries provenance "with the project"; acceptance "survive project relocation" | `.axcenity/` is gitignored (`crates/repo/src/repository.rs:118-128`) and left out of backups (`crates/project/src/backup.rs:106-108`): see EA04-03 |
| `docs/research/import-formats-and-plugins.md:12` ("What main has, 14 Nov") | "Import presets: Texture presets only… Nothing remembers how a model comes in" | Historical snapshot, now superseded by P7.3 in the same doc's stage table; worth a "superseded" note |

## Deliberately not recommended

- **A shared, team-wide cook cache (Unreal DDC or Unity Accelerator equivalent) now.** ADR-0008 deliberately keeps cooking per machine, and "no infrastructure before needed" applies. Content-addressed cache keys (EA04-09, long-term part) make sharing possible later at no cost. Trigger: a measured first-open cook of a real team project over about 10 minutes.
- **KTX2/ASTC/ETC2 or multi-format cooking.** Mobile is deferred by policy (ADR-0008 "Revisit formats when mobile is planned"); this belongs to the AXP thread, not this audit.
- **Redirector files (Unreal-style).** Axcenity rewrites references eagerly on rename and has IDs. Redirectors would be a second mechanism for the same problem and leave clutter. EA04-12 and EA04-13 close the remaining gaps instead.
- **An Addressables or asset-bundle system and DLC packs.** No current product need (single-pack games, M9). It would add a runtime content-catalogue layer before anyone needs it. Revisit with Axcenity Online UGC distribution.
- **Reading USD, FBX or Alembic in the player.** ADR-0027's convert-on-import decision is sound (the player never links `openusd`). Alembic remains rightly deferred (P7.5).
- **A database-backed asset registry (SQLite) replacing sidecars.** Sidecars plus committed JSON are diffable and merge-friendly, which is a real advantage over Unity's binary Library. The scale problems are solved by in-memory indexes updated from watcher deltas (EA04-05/06/07), not by a new store.
- **Moving import to a separate process or daemon (Unity's out-of-process importers).** The panic-catching loaders (`load_models` `catch_unwind`, `convert` `catch_unwind`) already give crash isolation where it matters.
