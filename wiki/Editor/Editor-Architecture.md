---
title: Editor architecture
type: system
status: current
implementation: implemented
crates: [editor, editor-kit, locale, editor-tools, editor-model-studio, editor-node-graph, editor-ui-designer, plugins]
source: [crates/editor/src/main.rs, crates/editor/src/script_completion.rs, crates/editor/src/scripts/assist.rs, crates/editor/src/luau_check.rs, crates/editor/src/app/luau_checks.rs, crates/editor/src/app.rs, crates/editor/src/play.rs, crates/editor/src/play/multi.rs, crates/editor/src/viewport.rs, crates/editor/src/layout.rs, crates/editor/src/theme.rs, crates/editor-kit/src/lib.rs, crates/editor-kit/src/theme.rs, crates/editor-kit/src/widgets.rs, crates/editor-kit/src/responsive.rs, crates/editor/src/history.rs, crates/editor/src/cooking.rs, crates/editor/src/profiler.rs, crates/editor/src/start/nav.rs, crates/plugins/src/lib.rs, crates/plugins/src/api.rs, crates/plugins/src/actions.rs, crates/plugins/src/bundle.rs]
docs: [docs/architecture.md, docs/editor/shell.md, docs/editor/translations.md, docs/architecture/play-mode.md, docs/editor/selection.md, docs/editor/transforms.md, docs/editor/tree.md, docs/editor/scripts.md, docs/editor/plugins.md, crates/editor/CLAUDE.md]
verified: 2026-11-11
verified_commit: 19c7179d
tags: [system/editor]
---

# Editor architecture

> [!summary]
> `axcenity-editor` is an **eframe/egui 0.32** app (168k lines, one crate) with **egui_dock** panels that can float as real OS windows. `EditorApp` holds the editor state; `app.rs` runs each frame and its children (`app/*.rs`) hold one responsibility each. The **viewport** draws through `render::TextureRenderer` on eframe's own wgpu device. **Play** runs the game in-process on a deep copy of the edit world through the shared frame schedule. Lua **plugins** extend the ribbon and dock. Specialized tabs (Model Studio, Animation, UI Designer, Material, Sequencer, graphs, Terrain Studio) are on [Specialized editors](Specialized-Editors.md). **Implemented**; splitting into sub-crates is planned (L6).

## Architecture

```mermaid
flowchart TB
  EF[eframe::run_native<br/>window, event loop, wgpu device] --> APP[EditorApp]
  APP --> CH["app/chrome: menus, ribbon, panes,<br/>command palette"]
  APP --> ED["app/edits: selection, tools, undo<br/>(History)"]
  APP --> TO[app/tree_ops: insert, delete, reparent]
  APP --> FI["app/files: import, export,<br/>script files, watch"]
  APP --> SE["app/session: open, Play"]
  SE --> PLAY["play.rs Session / play/multi.rs Play<br/>Sim + schedule EDITOR_PLAY"]
  APP --> VP["viewport.rs: TextureRenderer,<br/>input, overlays, game input"]
  VP --> SCN[scene::build_draw_list]
  APP --> BG["background threads: cooking,<br/>project load, thumbnails, watcher"]
  APP --> PL["plugins: EditRuntime (script)<br/>+ plugin API"]
```

- **State**: `EditorApp` (the audit counted 109 fields) is split by behavior across `app/*.rs` files; big modules are a parent file plus a same-named folder (`docs/architecture/crates.md`, "Where the big files split").
- **Edits** route through `EditorApp::change` (or `change_many`) so undo and history stay consistent; asset files through `History::record_asset`, world-and-files steps through `History::record_world_and_files`.
- **Design system** (the `editor-kit` crate, re-exported at the editor's crate root so `crate::theme` paths are unchanged): colors from `theme::palette(ctx)` tokens, controls from `widgets.rs`, layouts that fit a 260-point column from `responsive.rs` (`toolbar`, `form`, `split`). See the design-system audit `docs/research/usability/design-system.md` (DS1–DS27, V1–V26); its Phase 1 (finished tokens: graph canvases read `theme::Canvas`, three radius tokens, one overlay palette `theme::overlay`, one changed-from-default mark) landed in PR #66.

## Play mode

Play (F5) autosaves if needed, clones the World (every `InstanceId` stays valid), reads scripts from disk, and creates a fresh `ScriptRuntime` and `Physics`; each editor frame `Session::frame` runs the `EDITOR_PLAY` schedule under `catch_unwind` with the real elapsed time (≤ 0.1 s). Properties edits during Play change the game world (no undo); **Keep** pins copy chosen values back at Stop as one undo step. Breakpoints pause the session. Several clients (1–8) are separate `Session`s over the in-memory loopback with an emulated network. **Run** (F8, roadmap G14) is the same with one `Session` marked as a server with no player (`ScriptRuntime::set_dedicated`, as `axcenity-server`): Scripts and physics run, no character spawns, LocalScripts don't start, and the fly camera stays the view. The **Play menu** (2026-11-30) shows Play in the Scene View, a Window, Fullscreen or Windowed fullscreen: the same session drawn by the viewport into an immediate egui viewport of its own (`app/game_window.rs`), hearing that window's keys and mouse, so Properties, breakpoints and Stop work as before. Full behavior: `docs/architecture/play-mode.md`; lifecycle diagram: [Execution lifecycle](../Architecture/Execution-Lifecycle.md#play-and-stop).

## Plugins

Lua plugins (`plugins` crate, Phase 54): `plugin.json` manifests found in plugin folders, project-only file access, and an API (`plugin`, toolbars, dock widgets, `Selection`, `ChangeHistoryService`, mouse, settings, retained viewport drawing and drag handles in `draw.rs`, Properties rows in `rows.rs`, importers and Assets panel items in `assets.rs`, Ctrl+K commands with shortcuts and Explorer menu items in `actions.rs`, and `ModelImported` (inside the import's undo step), `Unloading`, `OpenScript` and `Notify`; `plugin.ApiVersion` is 3) run in `script`'s long-lived `EditRuntime` against the edit world. Creators scaffold, pack and share plugins as `.axcenity-plugin` zips (`plugins::bundle`); the Plugins panel and Depot **Packs ▸ Import plugin…** install them. Undo, the ribbon and dock tabs are the editor's (`app/plugins.rs`). A project's own plugins run only once the person trusts them on that computer, by project path and a fingerprint of the plugin's files (`plugins::content_hash`, kept in the editor's `Plugins.json`, REM-P0-05); a plugin changed while the project was closed asks again. Keep `definitions/axcenity-plugin.d.luau` in step with `api.rs` (a test checks). The player must never depend on `plugins`.

## Recent additions (2026-11-11)

- **Universal search** (Ctrl+K; `command_palette.rs`, `app/search.rs`): one fuzzy-ranked list over commands, tools, scripts, assets, levels, objects and settings, each provider re-listed only when its stamp changes; the command palette (Ctrl+Shift+P) and Quick Open (Ctrl+P) are views of it.
- **Cohesion pass CP2** (ADR-0024): one categorical palette for the whole editor (`theme::Hue`, the block categories' colours) that tints the ribbon's group captions; one toolbar menu button (`widgets::menu_button`, same height as `widgets::button`) and one menu-item shape with an icon column (`theme::menu_item`, Settings > Appearance > Menu icons: Left or Centered); ribbon captions on one baseline; the Console's command line and completions bounded; the Blocks bar hint truncates. The Scene tab can close: a **Welcome** tab (`Pane::Welcome`, `app/welcome.rs`) holds the documents' place while no document is open (`Layout::keep_a_document`). The start screen's reading glass is only on Learn, Documentation and API Reference, and those pages scroll inside it.
- **Cohesion pass CP3** (ADR-0024): one open action for the Explorer (`app/open.rs`, `explorer::opens_with`): a double-click opens a script's tab (shown again if open), UI in the UI Designer, an Animation's clip or an Animator's state machine in the Animation tab, and frames a part or Model in the viewport (`Viewport::frame`). Scripts inside objects switch Code ↔ Blocks like Rename or Move… (`project::plan_switch`, one undo step for the file and every copy's `SourceFile`), and their block files open in a Blocks tab.
- **Cohesion pass CP4** (ADR-0024): `axcenity_blocks::catalogue` describes every block and reporter (an exhaustive `match`, so a new one must be described to build) and turns each graph `NodeSpec` into the same `NodeInfo`; the kit's `widgets::info_card`, drawn through `node_graph::node_card`, is the one tooltip of the Blocks palette, the block Graph view's nodes and menu, and the UI Event Graph, Behavior Tree and Dialogue editors.
- **Cohesion pass CP5** (ADR-0024): the **Object Viewer** (`editor-tools/src/object_viewer.rs`, `Pane::ObjectViewer`) draws a copied subject in a `World` of its own through `preview::Canvas`, so the scene and undo never see it; orbit, pan, zoom, frame, lighting presets, floor and sky; it redraws only when its view, size, subject or loading textures change (otherwise `Canvas::show_last`). Opened by **View** in the Explorer's and Assets' menus (`app/open.rs`); boxed in `EditorApp`, since two worlds inline overflowed a test thread's stack.
- **Design system Phases 2–5**: errors stay until seen; one way to open and close windows and dialogs; Explorer and Console draw only what's visible; Properties edits every selected item; Explorer arrow keys; a **shortcut table** (`shortcuts.rs`, every shortcut one `Action` with a context); layout presets; Increase contrast.
- **Script completion** (G4 stage 1; `crates/editor/src/script_completion.rs`, `crates/editor/src/scripts/assist.rs`): code tabs list members after `.`/`:` and names on Ctrl+Space, and show an engine call's signature after `(`/`,`. It reads `axcenity_script::api_reference()` (the luau-lsp definitions' tables) and follows chains and locals' declarations against the edit world; no type checking. Stage 2 (`crates/editor/src/luau_check.rs`, `crates/editor/src/app/luau_checks.rs`) runs `luau-lsp analyze` as a child process on a background thread when a tab's code goes quiet, and underlines errors and lints; luau-lsp is found, not shipped (`AXCENITY_LUAU_LSP`, the PATH, or VS Code's Luau extension).
- **Go to Definition** (G4's gap, competitive roadmap item 4; `script_completion::definition_at`): F12 or Ctrl+click in a code tab. The same `Resolver` that types chains for completion finds the Instance a chain names (opened through `EditorApp::open_instance`, the Explorer's double-click path) or the API entry of a member (Help > Learn's API page); a local's declaration is found by line, nearest before the cursor. The tab hands anything outside itself to the editor through `ScriptTabs::take_definition`.
- **Luau language server, shipped** (scripting priority 2; `crates/editor/src/luau_lsp.rs`, `luau_check.rs`): `packaging/luau-lsp.toml` pins luau-lsp (version, each OS's archive size and SHA-256). `packaging/stage.py` puts it in every package's `tools/` with its MIT license; `luau_check::find` prefers `AXCENITY_LUAU_LSP`, then the shipped copy, then one downloaded into `<data>/Tools/` (a source build: a bar over Lua code tabs and Settings > External tools offer it; checked against the pin before unpacking), then PATH and VS Code's extension. Each check runs `luau-lsp analyze --platform roblox` against a mirror of every project script plus a sourcemap of the game tree (`EditorApp::project_files`), so `require`s of ModuleScripts are followed; the definitions it uses drop the engine's `require` declaration.
- **Scripts inside objects** editor support (Insert Script into a selected object creates `objects/<name>/Script.server.lua`).
- [MCP server](MCP-Server.md) and [Depot](Toolbox.md).
- **UI prefabs** (G5): Save prefab and Export Package take ScreenGuis and UI elements with their `SourceFile` LocalScripts.
- **Version Explorer** and the updater ([Release process](../Development/Release-Process.md)); **Profiler › Memory** (G7).
- **egui 0.36** since M12: wheel deltas summed per frame (`wheel.rs`); tests run frames through `theme::run`.
- **UI polish pass** (2026-11-21; `docs/editor/shell.md`): Play, Run and Stop pinned at the right of the ribbon's tab row on every tab (the built-in tabs drop the Game group); the ribbon left-aligned by default; group captions neutral grey with the category hue only in the bar under them (the ADR-0024 palette still marks each group); Explorer rows brighter, roomier and striped, with Scripts / Parts / UI quick filters (`explorer::KindFilter`); Properties' empty state offers place settings, recent selections and Project Settings; a viewport bar (`app/viewport_bar.rs`: camera speed, grid snap, Shaded/Wireframe, FPS and draw calls); a shorter default bottom dock with a collapse chevron on stacked panels and an accent line on active dock tabs (`layout/dock_chrome.rs`).
- **Start screens** (2026-11-30; `docs/editor/shell.md`): one shared component, the kit's `opener.rs` (draw only: Recent, what was found with a filter, Create buttons; returns `Picked`), and `app/openers.rs` (the editors' list, `RecentEdits` per project and tab saved under "recent edits", object scans cached on the world's versions, `note_opened` each frame, picks: files to the tab, objects selected). Every tab that edits an existing file or object shows it with nothing open, in place of its own empty text; tabs in other crates (Model Studio) just return early and the app draws it below their toolbar. The UI Designer reopens the ScreenGui designed last.
- **Insert menu by location** (2026-11-30; `docs/editor/tree.md`): an Explorer row's Insert ▸ offers only what goes inside that kind of row. The rules are one data table, `tree::FITS` (`crates/editor-tools/src/tree/places.rs`): a `Place` per kind of row (`tree::place_of`: each service, Folder, Model, part, MeshPart, Attachment, Spline, GraphicsVolume, UI, Sound, SoundGroup) and the objects and scripts it takes. `explorer/insert_menu.rs` plans the menu from the full layout (`plan`, pure and tested), flattening small menus, and keeps everything under **All Objects ▸**. `app/insert_place_tests.rs` checks that what a row offers really lands inside it.
- **Placeable cameras** (2026-11-30; `docs/editor/transforms.md`, Cameras): Camera viewpoints show as icons with their frustum (`MarkerKind::Camera` in `scene::light_markers`), select, drag and take the Move and Rotate handles like free-standing lights (`ClassName::can_stand_free`; a Camera's Position stays in the world even inside a part, `scene::mount_of`). **Look through** (`app/cameras.rs`) makes the Scene view the Camera, with its field of view (`Viewport::set_looking_through`), and flying moves the Camera one undo step per move, then **Confirm** (Enter) keeps it and **Cancel** (Escape) puts it back with the view (2026-12-22), with the field of view in the same bar; **Move to view** puts it where the view is. In the game `workspace.CurrentCamera = camera` follows a Camera each frame, so tweens and Sequence keys on it move the view.
- **Teleport bookmarks** (2026-12-22; `docs/editor/shell.md`): `bookmarks.rs` (data, per level, and the menu) and `app/bookmarks.rs` (jump, save, Ctrl+1 to 9 and Ctrl+Shift+1 to 9). Kept per computer in `.axcenity/bookmarks.json` like `layers.json`, outside the world and undo; saving reads the digit's physical key because Shift changes its logical key.
- **Tool menus** (2026-12-25; `docs/editor/shell.md`, Tool menus): every tool's menu over the Scene view goes through `EditorApp::tool_menu` (`app/tool_panel.rs`): one header (name to drag, Dock, ×), a resizable edge, drop on a panel to dock; each docks as its own `Pane` (`Pane::TOOL_MENUS`) and its place is a `MenuPlace` saved with the layout. `tool_panel_tests.rs` fails on any other `egui::Area` not listed with a reason.

## Integration and tooling

| Feature | Where |
|---|---|
| Profiler panel (Game and Graphics tabs) | `profiler.rs`, fed by `Session::cost` and `TextureRenderer::stats` |
| Background cooking of textures and models | `cooking.rs` ([Cooking](../Asset-Pipeline/Cooking.md)) |
| Asset Check and fixes | `asset_check.rs`, `app/asset_fixes.rs` over `project::check_assets`, `plan_fix`; duplicate files (R12) `project::find_duplicates`, Merge `project::plan_merge` |
| Performance Advisor (PI-5): measured findings apart from rules of thumb, fixes previewed and undone as one step | the `editor-advisor` crate (rules, Play watcher, panel), `app/advisor.rs` (`docs/editor/performance-advisor.md`) |
| Engine rebuild and relaunch (debug, source tree, `engine-dev` feature; engine hot-patching removed in Phase 89) | `rebuild.rs`, `relaunch.rs`, `app/engine.rs` |
| Build Game, `--build-game`, `--cook` | `build_game.rs`, `cooking.rs` |
| Build profiles (R13: menu, picked profile, report in Output) | `app/files/export.rs`, `app/chrome/menus.rs` (`build_profile_menu`), `app/native_menu.rs` |
| Visual-debug overlays, debug views (`debug-views` feature of `render`) | `viewport/overlays.rs`, `viewport/view_mode.rs` |
| Steady frames on VRR displays | `EditorApp::keep_frames_steady` ([Hardware notes](../Performance/Hardware-Notes.md)) |

## Performance

- **Measured** (audit, `docs/research/usability/design-system.md` A9): costs of the editor UI itself were measured there; open items include drawing only visible Explorer rows (V7) and a bounded Console log (V8).
- Incremental rebuild of the editor binary about 5–6 s; cold build about 6 min on a laptop (`docs/development.md`). L6 targets about 2 s.

## Testing

956 tests. Drawing tests use `theme::test_context()` and save PNGs to `AXCENITY_SNAPSHOTS` for inspection; `bench_project_play` (`AXCENITY_BENCH_PROJECT`, `AXCENITY_BENCH_FRAMES`) benchmarks Play.

## Limitations

- One giant crate (now ~168k lines; about 50k more are in its sub-crates); `EditorApp` has ~118 fields. G11 (L6) splits it one step at a time: first the shared UI base into `editor-kit` (4.8k), then one panel family per crate: the Depot tab (`editor-toolbox`, 4k), Graphics Benchmark (`editor-benchmark`, 3k), the Performance Advisor (`editor-advisor`, 2.1k), the Model Studio (`editor-model-studio`, 13k), the generic node-graph editor (`editor-node-graph`, 2.6k) and the UI Designer with its style panel and UI handles (`editor-ui-designer`, 13.5k). What those panels share with the editor moved under them into `editor-tools` (9k): gizmo, snapping, the shortcut table, Animation's posing and preview, and small types and rules (`Edit`, `Field`, the Assets panel's tiles, the Instance-tree rules). Each keeps its old path in the editor through a re-export, so moves stay pure.
- egui repaints the whole editor every Play frame; panics while *drawing* the Play world aren't caught yet.
- Editor Play can't host or join a real network game (loopback only).
- Only the window chrome, start screen, Settings, Explorer, Properties, Output, Tree Studio, Character Studio, the Sequencer, the Animation editor, Model Studio, UI Designer, the Terrain Studio, Scatter, the Weather inspector, the building tools, the Team Board, the Animator inspector, the Render movie window, the Data Table, model and animation import, Collaborate, the project repository, Version History, Plugins, the Material editor, Layers, the Input map, the Camera view, the Block editor, the Axcenity Account window, the Assets panel, the viewport tools, the Depot window, the Advisor, the update installer, Collaborate setup, the Profiler, the command palette and search, the settings search, the Graphics cost notes, the macOS menu, the material graph, the UI Event Graph, behavior trees, dialogues and the Advisor's findings, the AI connections page and the ray tracing "in use" line are translated ([ADR-0064](../Architecture/Architecture-Decisions/ADR-0064-Editor-Translations-Keyed-By-English-With-System-CJK-Fonts.md)); some `format!`-built text, the guided tours (a screenshot test) and what MCP tools answer a client still show English, and right-to-left or joined scripts can't be drawn.

## Development guidance

- Don't hardcode chrome colours; route color buttons through `color_palette::edit_srgb`; every new menu item or ribbon button needs a `Command` (a test checks the palette can run them all).
- Don't call egui `Context`/`Response` methods inside an `input` closure.
- Keep eframe, egui and render on compatible wgpu majors.
- Wrap new interface text in `axcenity_locale::tr` (`tr_key` for stored keys) and add its translations; `python scripts/i18n/strings.py check` fails otherwise (`docs/editor/translations.md`).

## Related documentation

`crates/editor/CLAUDE.md` (file map), `docs/editor/*.md`, `docs/architecture/play-mode.md`; [Specialized editors](Specialized-Editors.md)
