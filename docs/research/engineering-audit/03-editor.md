# EA03: Editor and user experience

Agent 03, audit of 2026-12-01 against `main` at 6044416. Read-only; no builds. Line counts are `wc -l`. "Non-test" means files not named `*_tests.rs`/`tests.rs` and not under a `tests/` folder.

## Summary

The editor is a capable product whose shared UI base is good and getting better: `editor-kit` tokens and widgets, one graph canvas for every graph view (Phase 91), one shared start screen component (`opener.rs`), universal search (Ctrl+K), a shortcut table with rebinding, one selection model, a shared gizmo and snapping, Play that keeps edits safe, idle frame pacing, and drawing tests with snapshots. The usability passes (U1–U20), design system phases 1–6 and cohesion pass CP2–CP9 are real and mostly verified in code.

The weak spot is the layer *between* the studios and the app. There's no `Studio` or `Document` abstraction, so every editor is wired by hand into about a dozen places in a god object (`EditorApp`: 188 fields, up from the 109–118 the docs cite). That shows up as:

1. **Undo is fragmented and routed by the mouse.** There are ten undo stacks. Ctrl+Z goes to whichever studio is *hovered*, while Edit ▸ Undo and Undo History always act on the world. Some stacks have no limit: the Model Studio clones the whole mesh on every step, and import and delete steps keep file bytes in memory (EA03-1, EA03-2).
2. **The dirty and save tracker (CW3.1) is incomplete.** Tree Studio edits aren't in the close prompt or the title `*`, so they're lost without a prompt. The Character Studio tab's lip sync isn't tracked. Studio documents survive a project switch and would save into the wrong project (EA03-3, EA03-4, EA03-5).
3. **Studios each reimplement the same pieces.** There are nine orbit cameras with three different meanings for the right mouse button, seven copies of the "document + undo + saved" pattern, Behavior Tree and Dialogue near-clones, and several scattered "open this file" paths. The G11/L6 split is marked Implemented while the editor crate grew to 218k non-test lines (EA03-7, EA03-11, EA03-13, EA03-16).

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| App frame and state | 3 | `crates/editor/src/app.rs:224` (struct), `app.rs:1871` (frame) | 188-field `EditorApp`; ~214 files in `app/`; one long `frame` orchestrates everything |
| Docking, floating windows, layout presets | 1 | `layout.rs`, `layout/floating.rs`, `layout/presets.rs`, `app/layouts.rs` | egui_dock 0.21; panels in OS windows; saved and preset layouts (V17) |
| Scene viewport | 1 | `viewport.rs`, `viewport/input.rs` | Roblox and Unity-like fly/orbit/pan; view cube; overlays |
| Preview viewports in studios | 3 | `editor-tools/src/preview.rs:341`, `object_viewer.rs:340`, `editor-model-studio/src/view.rs:521`, `effect_editor.rs:546`, `character_studio.rs:407`, `character_workspace/stage.rs:15` | Nine orbit cameras, inconsistent bindings (EA03-7) |
| Explorer | 1 | `explorer.rs`, `explorer/insert_menu.rs`, `editor-tools/src/tree.rs` | Filter, keys (V6), visible rows only (V7), open action (CW3.2) |
| Properties | 1 | `properties.rs`, `properties/{groups,files,values}.rs` | Descriptions (U6), filter (U7), reset (U10), multi-edit (V5) |
| Asset pickers in Properties | 2 | `app/files/pickers.rs:23`, `properties/files.rs:31` | System file dialogs only, plus drag-drop for some (EA03-10) |
| Asset browser | 1 | `asset_browser.rs`, `asset_browser/panel.rs` | Double-click places; Edit… items per kind |
| Selection | 1 | `app/edits.rs`, `docs/editor/selection.md` | One world selection shared by Explorer, viewport, Properties |
| Undo/redo | 3 | `history.rs:356`, `app/edits.rs:1371`, 9 side stacks | Hover-routed, menu shows the world only, unbounded (EA03-1, -2) |
| Dirty/save tracking | 3 | `app/documents.rs:70`, `app/files.rs:199` | Tracker exists but isn't the only list; Tree Studio missing (EA03-3) |
| Keyboard shortcuts | 2 | `editor-tools/src/shortcuts.rs` (106 actions, rebinding) | ~14 bypasses (EA03-6) |
| Menus, ribbon, palette, native menu | 3 | `app/chrome/menus.rs`, `app/native_menu.rs`, `app/chrome/toolbar.rs`, `app/command_palette.rs` | Same commands described 3–4 times, tied by tests (EA03-14) |
| Universal search (Ctrl+K) | 1 | `command_palette.rs`, `app/search.rs` | Providers stamped; palette and Quick Open are views of it |
| Open actions | 2 | `app/open.rs:13`, `app/command_palette.rs:1570`, `app/chrome/panes.rs:419` | Explorer has one; file paths don't (EA03-16) |
| Start screens and openers | 1 | `editor-kit/src/opener.rs`, `app/openers.rs` | One component for every editor's empty state |
| Character Studio workspace | 1 (internally) | `character_workspace.rs` + folder (17.8k src, 11.2k tests) | Intent architecture, own shell, own undo; an island (EA03-13, -18) |
| Character Studio tab (face) | 2 | `character_studio.rs`, `app/character_studio.rs` | Lip sync not tracked or undoable (EA03-3) |
| Model Studio | 2 | `crates/editor-model-studio` (16.1k) | Strong feature set; snapshot undo with no limit (EA03-2) |
| Animation, Sequencer | 1 | `animation/` (17.9k), `sequencer.rs` | Shared timeline; undo through world History |
| Material, Behavior Tree, Dialogue, Data Table, UI graphs | 3 | `material_editor.rs`, `behavior_tree.rs`, `dialogue_editor.rs`, `data_table.rs`, `app/ui_graphs.rs` | Duplicated document and undo code (EA03-11) |
| Block editor | 3 | `block_editor.rs` (3,984), `block_editor/` (12.4k src total) | Six exhaustive matches over 209 `BlockKind`s (EA03-12) |
| Node graph canvas | 1 | `crates/editor-node-graph/src/canvas.rs` | Shared by all seven graph views |
| UI Designer | 1 | `crates/editor-ui-designer` (15.3k) | World edits through History; Event Graph has its own stack |
| Terrain Studio, Scatter | 1 | `terrain_studio.rs`, `scatter_pane.rs` | Chunk-delta undo steps; scatter autosaves |
| Tree Studio | 2 | `tree_studio.rs`, `app/trees.rs` | Own undo (100 steps); unsaved not tracked (EA03-3) |
| Effect (VFX) tab | 1 | `effect_editor.rs`, `app/effect_tab.rs` | Edits are world undo steps |
| Plugins | 1 | `crates/plugins`, `app/plugins.rs` | Sandbox, project-only files, undo through History |
| MCP integration | 1 | `crates/mcp`, `app/mcp/` (11.2k) | Every write is one undo step with rollback (`app/mcp/ops.rs`) |
| Profiler, debugger, Advisor, Benchmark | 1 | `profiler.rs`, `crates/editor-advisor`, `crates/editor-benchmark` | Captures and reports (PI-2, PI-5) |
| Accessibility | 2 | `editor-kit/src/theme.rs:613` (reduce motion, contrast), `:1627` (UI scale), AccessKit via eframe | No keyboard pane switching; canvases unlabeled (EA03-17) |
| Editor frame cost | 2 | `app.rs:2134`, `app/session.rs:1247` | Bookkeeping every frame is not tied to revisions (EA03-8) |
| Modularization (G11/L6) | 2 | workspace `crates/editor*` | Marked Implemented; core crate grew (EA03-13) |

## Findings

### EA03-1: Ten undo stacks, chosen by mouse hover; Edit menu and Undo History only know the world
- **Status:** 3
- **Evidence:** The world `History` is at `crates/editor/src/history.rs:356-358`. Side stacks: `data_table.rs:43-44`, `dialogue_editor.rs:35-36`, `behavior_tree.rs:35-36`, `material_editor.rs:81-82`, `app/ui_graphs.rs:26-27`, `tree_studio.rs:68-69`, `app/block_undo.rs:20-22`, `crates/editor-model-studio/src/lib.rs:183-184`, `character_workspace/edit.rs:31`.
  - Dispatch is by pointer: `app/edits.rs:1371-1416` (`undo`) and `:1441-1478` (`redo`) check `has_pointer()` in a fixed order. For example, `material_editor.rs:292-294` returns `self.hovered`.
  - Edit ▸ Undo labels and runs the world step: `app/chrome/menus.rs:363-381` uses `self.history.undo_label()`. Clicking the menu means the pointer is over the menu, so no studio is hovered and the world is undone.
  - Edit ▸ Undo History lists only the world (`app/chrome/menus.rs:405`, `:883-886`).
  - The Character workspace binds Ctrl+Z itself (`character_workspace/shell.rs:446-466`).
- **Impact:** The same key does different things depending on where the mouse rests. Say you edit a material, then move the mouse onto the Explorer and press Ctrl+Z: the *world* is undone out of sight. That is the "invisible damage" bug BL2 fixed for blocks, now systemic. The menu says "Undo Move Pad" while Ctrl+Z over a graph undoes a node edit. Keyboard-only users can't reach a studio's undo without the mouse.
- **Recommendation:** Keep per-document histories (correct for file documents). Route them through one `UndoTarget` trait: `label()`, `labels()`, `undo()`, `redo()`. The target is the **active document tab**: the last-focused dock leaf, which egui_dock exposes. Fall back to the world. The pointer becomes only a tie-breaker. The Edit menu, the ribbon's undo, Undo History and Ctrl+Z all read the same target. The same trait serves EA03-5.
- **Acceptance:**
  - Test: edit a material, move the pointer over the Explorer, press Ctrl+Z. The material step is undone and the world is unchanged.
  - The Edit menu reads "Undo <material step>" while the Material tab is active.
  - Undo History lists the active document's steps.
  - All ten stacks implement the trait. `edits.rs` undo and redo shrink to one dispatch with no per-studio `if` chain.
- **Priority / size:** P1 / M
- **Extends:** NEW (follow-up of U20-B1, U17, CW3.1)
- **Compares:** Godot 4's `EditorUndoRedoManager` keeps a history per scene plus a global one, chosen by the object being edited, and the Edit menu uses the same choice. Unity and Unreal use one transaction buffer that any editor's Ctrl+Z and the Undo History window share. None of them route by hover.

### EA03-2: Undo memory has no limit; the Model Studio snapshots whole meshes per step, and imports keep file bytes
- **Status:** 3
- **Evidence:** In the Model Studio:
  - `Snapshot` holds a whole `ModelDoc` (`crates/editor-model-studio/src/lib.rs:152-158`, `:280-288`).
  - `record` pushes with no limit (`:320-325`). Every sculpt stroke snapshots (`sculpt.rs:297`, `:424`).
  - `EditMesh` is plain `Vec`s, not shared (`crates/mesh_edit/src/half_edge.rs:71-83`), so each step copies positions, half-edges and faces of every object. Paint layers are `Arc`-shared (`mesh_edit/src/paint.rs:164`), so paint steps are cheaper.

  The world `History::push` (`history.rs:939-952`) never drops steps. `BlobChange` keeps whole file bytes (`history.rs:186-190`) for imported packages, imported models and deleted assets (`history.rs:29-33`). The bounded stacks are blocks (`app/block_undo.rs:50`) and Tree Studio (`tree_studio.rs:37`, 100).
- **Impact:** At about 48 B per half-edge (`half_edge.rs:32-43` fields), a 100k-triangle sculpt is about 15 MB per step, so a 200-stroke session is about 3 GB. Imports of large asset packs stay resident until the project closes. On the 16 GB machines Axcenity targets this ends in an OOM: a crash that loses unsaved work.
- **Recommendation:**
  - Add an editor-wide undo budget, with a default such as 512 MB and a setting. Each stack reports `bytes()`. The oldest steps are dropped first, with one Output line when that happens.
  - Model Studio: store meshes as `Arc<EditMesh>` with copy-on-write (as paint layers already are), so unchanged objects are shared across snapshots. Better, keep sculpt strokes as vertex-position deltas.
  - Blob steps over a threshold (for example 8 MB) spill their bytes to `.axcenity/undo/` and read them back on undo.
- **Acceptance:**
  - Test: 200 sculpt strokes on a 100k-triangle object keep the studio's undo under 256 MB (byte count from `bytes()`).
  - Importing a 1 GB package raises resident undo memory by less than 16 MB.
  - Undo of the import still restores the files (existing tests pass).
- **Priority / size:** P1 / M
- **Extends:** NEW (PI Phase 15 editor row)
- **Compares:** Blender has an Undo Memory Limit and Undo Steps (32) in Preferences. Unity serializes diffs.

### EA03-3: The document tracker (CW3.1) isn't the only list. Tree Studio and Character Studio tab edits are lost with no prompt
- **Status:** 3
- **Evidence:** `app/documents.rs:1-9` says "a new editor is added in one place". Yet:
  - `modified_documents` (`app/documents.rs:70-130`) has no Tree Studio entry, although `TreeStudio::unsaved` exists (`tree_studio.rs:187-189`).
  - `save()` keeps its own hand-written OR list, which *does* include it (`app/files.rs:230-236`).
  - `unsaved()` reads only the tracker (`app/edits.rs:59-61`). It drives the quit prompt (`app.rs:1879`) and the title `*` (`app/session.rs:1571-1573`).
  - Opening a project throws the recipe away (`app/session.rs:429`).
  - The Character Studio tab's lip sync sets `dirty` (`character_studio/lip_sync.rs:336`, `:386`, `:413`, `:517`) but is in neither the tracker nor `save()`. Only its own Save clears it (`app/character_studio.rs:75`).
- **Impact:** Data loss. Edit a tree recipe (or a lip sync) with the world saved, then quit or open another project: no prompt, edits gone. This is CF9 coming back in the exact shape CW3.1 was meant to make impossible.
- **Recommendation:** Make the tracker the only list. `save()`, `unsaved()`, the prompt and Save All iterate registered documents. Add Tree Studio and the Character Studio tab's lip sync and profile. Better still, register them through EA03-5's trait so a missing studio is a compile error, not a review miss.
- **Acceptance:**
  - Red-first tests: edit only a tree recipe, then (a) the title has `*`, (b) quit asks, (c) "Don't Save" leaves the `.axtree` untouched. The same for a lip sync.
  - `files.rs` `save()` has no per-studio `unsaved()` calls.
- **Priority / size:** P0 / S
- **Extends:** CW3.1 / CF9 follow-up
- **Compares:** Unity and Unreal mark every dirty asset in one list. Godot lists every unsaved scene and resource in its close dialog.

### EA03-4: Studio documents survive closing and switching projects (suspected wrong-project save)
- **Status:** 3 (suspected; needs a red test)
- **Evidence:**
  - Closing resets the Animation tab, layer view, Asset Check, Advisor, script tabs and assets only (`app/session.rs:1411-1432`).
  - Opening resets the Animation tab, Behavior Tree, Dialogue, Data Table, Material and Tree Studio (`app/session.rs:424-429`), but not the Model Studio, Sequencer, Character Studio tab or Effect tab. A search finds no reset of `model_studio`, `sequencer` or `character_studio` in `app/session.rs`.
  - `save_model_studio` writes to the *current* project's folder plus the doc's relative path (`app/model_studio.rs:233-241`, `:336-341`).
  - The Model Studio doc is dropped only on "Don't Save" (`app/documents.rs:178-182`).
- **Impact:** A model opened in project A remains in the Model Studio tab after opening project B. Editing it and pressing Ctrl+S writes A's model into B at the same path, possibly over B's own file. The same may hold for a sequence or a lip sync.
- **Recommendation:** Give every studio one `reset_for_project()` called from both close and open, from the same registry as EA03-5.
- **Acceptance:** Test: open A, open a model in Model Studio, save, open B. The Model Studio, Sequencer and Character Studio tab are empty, and Ctrl+S in B creates no file that came from A.
- **Priority / size:** P1 / S
- **Extends:** CW3.1 follow-up
- **Compares:** Every reference editor closes asset editors when the project changes.

### EA03-5: No Studio/Document abstraction; adding an editor means editing about 12 places in a 188-field god object
- **Status:** 3
- **Evidence:** `EditorApp` has 188 fields (`app.rs:224` to about `:670`; the docs say 109–134). A new document editor needs, by hand:
  - a `Pane` variant (`layout.rs:35`), its label and icon, and `is_document` (`layout.rs:354-367`)
  - a draw arm (`app.rs:718-773`)
  - a palette `Command` (`app/command_palette.rs`) and a native menu twin (`app/native_menu.rs:1-11`)
  - undo and redo arms (`app/edits.rs:1371-1478`)
  - tracker and save entries (`app/documents.rs:70`, `app/files.rs:230`)
  - open and close resets (`app/session.rs:424`, `:1411`)
  - `open_target` (`app/command_palette.rs:1570`) and an opener (`app/openers.rs`)

  CW3.1 planned "a `Document` trait: path, state Saved/Modified/ChangedOnDisk, save, revert" (`docs/research/cohesion-pass.md`, CP3); what landed is a hand-written list. Test threads need 16 MB stacks for the app (`app/tests.rs:1175-1182`, 23 uses; QA-014).
- **Impact:** The bugs in EA03-1, -3 and -4 are what this costs: three studios were missed in three different lists. Every new studio adds fields and arms to the same files, which every parallel thread edits (merge conflicts).
- **Recommendation:** Add a `Studio` trait in `editor-tools` (or a new `editor-shell` module) with these methods:
  - `pane()` and `title()`
  - `draw(&mut self, ui, &mut StudioContext) -> Vec<StudioAction>`
  - `undo_target()` (EA03-1)
  - `documents()` with path, state, `save()` and `revert()`
  - `reset_for_project()`
  - `opens(path) -> bool`

  The app keeps a `Vec<Box<dyn Studio>>` (or an enum dispatch for zero cost) and iterates it in undo, save, prompts and resets. `StudioContext` is the L6 `EditorContext`: world, assets, history, selection and output, borrowed. Migrate one studio per PR, starting with Behavior Tree and Dialogue (EA03-11), which are the simplest.
- **Acceptance:**
  - A test-only dummy studio is registered with one line and shows up in the close prompt, Ctrl+Z routing, Ctrl+K and project reset, with no edits to `app.rs`, `edits.rs`, `documents.rs`, `files.rs` or `session.rs`.
  - `EditorApp` has fewer than 120 fields after the first six studios move.
- **Priority / size:** P1 / L
- **Extends:** G11/L6 (`EditorContext`), CW3.1, CW3.2
- **Compares:** Unreal's `FAssetEditorToolkit` plus `IAssetTypeActions`. Godot's `EditorPlugin` (`_handles`, `_edit`, `_make_visible`, `_get_unsaved_status`, `_save_external_data`, `_clear`) is exactly this list.

### EA03-6: The shortcut table is bypassed in the Character Studio, code tabs and parts of the Model Studio, so rebinding doesn't reach them
- **Status:** 2
- **Evidence:**
  - The table says "Handlers ask this table … instead of naming keys" (`crates/editor-tools/src/shortcuts.rs:1-10`). Rebinding overrides live at `:961-1003`.
  - Hard-coded keys:
    - `character_workspace/shell.rs:454-466`: Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y, Ctrl+S
    - `scripts.rs:965-990`: F12, F1, Ctrl+Z, Ctrl+Y
    - `scripts/assist.rs:79`: Ctrl+Space
    - `crates/editor-model-studio/src/lib.rs:1957`: Alt+Z
    - `crates/editor-model-studio/src/rig.rs:1093-1108`: W, R, E
  - `Context` has no Character Studio or code-tab group (`shortcuts.rs:37-73`).
  - `wiki/Editor/Editor-Architecture.md:55` says "every shortcut one `Action`".
- **Impact:** Someone who rebinds Undo or Save finds the Character Studio and code tabs still on the old keys. Settings ▸ Shortcuts doesn't list F12 (Go to Definition), Ctrl+Space or the rig keys, which hurts discoverability.
- **Recommendation:** Add `Action`s and `Context::CharacterStudio` and `Context::Code`, and route these call sites through `shortcuts::consume`.
- **Acceptance:**
  - A source-scanning test fails on `consume_key(` or `key_pressed(` outside `shortcuts.rs` except for Enter, Escape, Tab and arrow keys.
  - Tests show that rebinding Undo to another chord works in the Character Studio and a code tab.
- **Priority / size:** P2 / S
- **Extends:** V16, V23
- **Compares:** Unity's Shortcut Manager and Godot's Editor Settings ▸ Shortcuts cover every editor.

### EA03-7: Nine copies of the orbit camera, with three meanings for the right mouse button
- **Status:** 3
- **Evidence:**
  - Scene: right drag = fly-look with WASD, Alt+left = orbit, middle = pan (`viewport/input.rs:826-864`).
  - Model Studio: right or middle = orbit, Shift+middle = pan (`crates/editor-model-studio/src/view.rs:521-541`).
  - Object Viewer: left = orbit, right or middle = **pan** (`crates/editor-tools/src/object_viewer.rs:340-346`).
  - `preview::Canvas` (Animation, Import, Material): any drag = orbit, no pan (`crates/editor-tools/src/preview.rs:341-351`).
  - Effect tab: left = orbit, double-click resets zoom only (`effect_editor.rs:546-557`).
  - Character Studio tab: left = orbit (`character_studio.rs:407-419`).
  - Character workspace: its own `Orbit` (`character_workspace/stage.rs:15`, `:106-118`; drag at `shell.rs:534-541`).
  - More yaw/pitch copies: `material_editor.rs:959`, `animation/object_preview.rs:801`.
  - Each uses its own pitch clamps (−10..85, −89..89, −85..85, −60..75) and zoom ranges.
- **Impact:** Muscle memory breaks between tabs. Right drag looks around in the Scene, orbits in the Model Studio and pans in the Object Viewer. This is the most visible studio inconsistency, and each copy is a separate place to fix bugs.
- **Recommendation:** Add one `OrbitCamera` in `editor-tools` (frame, reset, orbit, pan, zoom, clamps from the subject's bounds) with one `NavigationScheme` setting: "Axcenity" (Scene-like: right = look/orbit, middle = pan, Alt+left = orbit, F = frame) and "Blender" for people who want the Model Studio's current keys. Every preview uses it.
- **Acceptance:**
  - All nine views call `OrbitCamera::input`. A parameterized test applies the same right-drag, middle-drag and wheel to each and asserts the same camera change.
  - A table in `docs/editor/transforms.md` lists the one binding set.
- **Priority / size:** P1 / M
- **Extends:** NEW (CP5 Object Viewer follow-up)
- **Compares:** Unreal's asset editors reuse the level viewport's controls. Godot has one 3D Navigation Scheme setting (Godot, Maya, Modo) for every 3D view.

### EA03-8: Every frame redoes dirty and warning bookkeeping without checking revisions
- **Status:** 3
- **Evidence:**
  - `app.rs:2134` calls `self.title()` each frame. It calls `unsaved()`, which calls `modified_documents()` (`app/session.rs:1571-1573`, `app/edits.rs:59-61`). That deep-compares every open graph, table, material and tree recipe with its saved copy (`behavior_tree.rs:40-41`, `material_editor.rs:86-87`, `data_table.rs:48-49`, `tree_studio.rs:90-91`), compares **every block script in the project** (`app/documents.rs:83-89`), compares every script tab's text (`scripts.rs:129-130`), and allocates the `Vec<Modified>` and its `String`s.
  - `app.rs:2149` `update_warnings` compares every project script's full source with its cache (`side_warnings.rs:96-106`) and rebuilds two `HashMap`s and badge strings each frame (`app/session.rs:1247-1273`). By contrast, the light-probe check next to it is revision-gated (`app/probes.rs:77-82`).
- **Impact:** This cost grows with project size and runs on every interactive and Play frame, on top of the "Panels cost about 3.5 ms in the debug editor" in PI Phase 15.
- **Recommendation:** Every document keeps a `revision: u64`, bumped on edit and saved on save, so dirty means `revision != saved_revision`. Cache the title and warnings on a combined revision stamp, as `app/search.rs` providers already do.
- **Acceptance:** Bench test with 500 scripts and 200 block scripts, an unchanged frame:
  - title plus warnings bookkeeping under 0.05 ms in release
  - zero heap allocations (counting allocator in the test)
- **Priority / size:** P2 / S
- **Extends:** PI Phase 15 ("Repainting everything each Play frame", status 2)
- **Compares:** —

### EA03-9: Panels mutate the app while drawing, then request another frame; the Character workspace's Intent pattern isn't used elsewhere
- **Status:** 3
- **Evidence:**
  - `app.rs` notes that "Each panel acts on what was done in it as soon as it's drawn" (`app.rs:2181-2182`).
  - `app/chrome/panes.rs` has 16 `request_repaint()` calls whose comments say "The Explorer was drawn before this change, so draw it again" (`:43-53`) and "Other panels may already be drawn this frame" (`:518-521`). There are 119 unconditional `request_repaint()` calls across the editor crates.
  - The Character workspace instead has panels draw from `&CharacterWorkspace` and return `Intent`s that only `shell.rs` applies (`crates/editor/CLAUDE.md`, `character_workspace/intent.rs`).
- **Impact:** Every edit costs two frames, and panels drawn earlier show stale state for one frame. Ordering bugs hide here (which panel saw which world), and it blocks moving panels into crates, because each needs `&mut EditorApp`.
- **Recommendation:** Adopt the Intent pattern app-wide through EA03-5's `StudioAction`. Panels get `&World` and context and return actions, applied once after the dock is drawn, then one repaint. Migrate Explorer and Properties first; they produce most of these repaints.
- **Acceptance:**
  - `app/chrome/panes.rs` has 0 "drawn before this change" repaints.
  - Test: a rename in Properties is shown by the Explorer on the same frame (snapshot).
  - `explorer_pane` and `properties_pane` take `&self` for drawing.
- **Priority / size:** P2 / L (incremental)
- **Extends:** G11/L6 (`EditorContext`)
- **Compares:** Godot and Unity inspectors record a change, apply it and redraw once.

### EA03-10: Properties picks files through blocking system dialogs; there's no in-editor asset picker
- **Status:** 2
- **Evidence:**
  - Texture, grading, sound and other pickers call `rfd::FileDialog::new()…pick_file()` synchronously (`app/files/pickers.rs:23-30`, `:45-55`, `:68-73`) from the controls in `properties/files.rs:31-60`, `:237-382`.
  - There are 40 synchronous `rfd` call sites across the editor crates and no `AsyncFileDialog`.
  - Drag-drop from Assets works for images and skies only (`properties/files.rs:81-96`, `:217-229`).
  - QA-023 notes that "the editor's other pickers (Import, textures, sky, Back Up) still fail silently" without a portal.
- **Impact:** Picking a texture already in the project means browsing the OS file tree. The editor stops drawing while the dialog is open, so Play, Collaborate sends and the MCP server stall. On Linux desktops without a portal the button does nothing.
- **Recommendation:** Add a kit `asset_picker` popup: a searchable list or grid of project assets filtered by `AssetKind`, with thumbnails from `asset_entry.rs`, Recent, and "From this computer…" (rfd, as now). Use it for every file-valued property and for studio slots (Model Studio materials, Effect textures).
- **Acceptance:**
  - Every `properties/files.rs` control opens the popup first.
  - Test: pick a project texture with the popup and no `rfd` call (the dialog stubbed to panic).
  - The editor draws while the popup is open.
- **Priority / size:** P2 / M
- **Extends:** QA-023 follow-up
- **Compares:** Unity's Object Picker, Godot's Quick Load and resource dropdown, Roblox Studio's asset dropdown in Properties.

### EA03-11: Seven copies of "document + undo + saved" code; Behavior Tree and Dialogue are near-clones
- **Status:** 7 (redundant)
- **Evidence:**
  - `behavior_tree.rs` (461 lines) and `dialogue_editor.rs` (446) differ in 215 diff lines after renaming the kind. `app/behavior_trees.rs` (246) and `app/dialogues.rs` (220) differ in 158 lines. The editor's CLAUDE.md calls the Dialogue tab "the same shape".
  - The pattern `{path, saved, value, undo: Vec<T>, redo: Vec<T>}` with `unsaved`, `unsaved_paths`, `has_pointer` and `undo`/`redo` is repeated in `behavior_tree.rs:28-43`, `dialogue_editor.rs:29-44`, `data_table.rs:38-50`, `material_editor.rs:75-89`, `app/ui_graphs.rs:20-34`, `tree_studio.rs:60-92` and `app/block_undo.rs:20-60`.
  - Only blocks and trees bound their stacks.
- **Impact:** Fixes such as a step limit, a revision counter (EA03-8) or focus routing (EA03-1) have to be made seven times. A new graph kind copies 700 lines.
- **Recommendation:** Add a generic `DocStack<T: Clone + PartialEq>` (value, saved, bounded undo/redo, revision) and a `GraphDocuments<L: NodeLibrary>` studio for NodeGraph assets. Behavior Tree and Dialogue become configurations: library, file extension, the class that follows them.
- **Acceptance:**
  - Behavior-tree-specific and dialogue-specific code is under 150 lines each.
  - The seven stacks use `DocStack`, so every stack is bounded.
  - The existing `behavior_tree_tests`, `dialogue_tests`, `ui_graph_tests`, `data_table_tests` and `block_undo_tests` pass unchanged.
- **Priority / size:** P2 / M
- **Extends:** NEW (V24 / Phase 91 follow-up: canvas shared, documents not)
- **Compares:** —

### EA03-12: The Block editor re-describes all 209 block kinds in exhaustive matches; `block_editor.rs` regrew to 3,984 lines
- **Status:** 3
- **Evidence:**
  - `BlockKind` has 209 variants (`crates/blocks-runtime/src/lib.rs:347-1586`).
  - In `block_editor.rs`: `block_category` (`:329-543`), `sections` (one function, `:1352-3077`, about 1,725 lines) and `reporter_parts` (`:3088-3525`).
  - `BlockKind::` is named 625 times in `block_editor.rs`, 327 in `block_editor/graph/nodes.rs` and 210 in `block_editor/palette.rs`, besides the runtime's translate, catalogue and `from_lua`.
  - Phase 6 (R12, `docs/research/usability/refactoring.md`) left the parent at 2,252 lines.
- **Impact:** Adding or renaming a block touches six or more files. The 1,725-line function is the hardest code in the editor to review. The CP4 catalogue already describes each block's name and pins, but not its layout.
- **Recommendation:** Extend `blocks-runtime/src/catalogue.rs` `NodeInfo` with category and a label template (text, slot kind and slot index pieces) as data. Generate `sections`, the palette entries and the graph node pins from it, keeping exhaustive `match`es only in translation.
- **Acceptance:**
  - `block_editor.rs` is under 1,500 lines.
  - Adding a test block kind touches at most 3 files (enum, catalogue entry, translator).
  - `every_block_draws_in_both_themes_without_changing_the_script` and the palette snapshots are unchanged.
- **Priority / size:** P2 / L
- **Extends:** CP4 (CW4.1) and Phase 6 R12 follow-up
- **Compares:** Scratch-blocks and MakeCode define blocks as JSON or annotation data, not per-block layout code.

### EA03-13: G11/L6 is marked "Implemented", but the core crate grew and the obvious next moves weren't made
- **Status:** 2
- **Evidence:**
  - `docs/research/competitive-development-roadmap.md:71` says "Implemented for every planned move".
  - L6 (`docs/research/engine-modernization-report.md:607`) targeted an `EditorContext` and "animation, model_studio, ui_designer, block_editor first", with incremental rebuilds going from 5–6 s to about 2 s.
  - Today the editor crate is 218,559 non-test lines (289k with tests), up from 168–177k. `EditorApp` has 188 fields. No `EditorContext` exists (no match for it in the editor crates).
  - Self-contained modules still inside the crate: `character_workspace/` (17,844 src plus 11,196 test lines; outside imports are only `crate::theme`, `widgets`, `snapshot`, `dialog` and `character_studio`), `animation/` (17,901; kit modules plus `asset_browser` and `output`), `block_editor/` (12,441).
  - QA-019: the editor test binary grows past 13 GB in one process.
- **Impact:** Rebuild and link times and test-binary memory scale with this crate. Nine agents and threads edit it in parallel.
- **Recommendation:**
  - Move `character_workspace` (it already has its own shell and Intent contract) to `editor-character-studio`, then `animation` to `editor-animation` and `block_editor` to `editor-blocks`, each a pure move with re-exports, as the earlier G11 moves were.
  - Measure incremental rebuild time after touching a panel file, before and after.
  - Set the roadmap row to status 2 until the `EditorContext` exists (EA03-5).
- **Acceptance:**
  - Three new crates, and the editor crate under 170k non-test lines.
  - The incremental rebuild of `axcenity-editor` after editing one Character Studio file is recorded in `docs/benchmarks.md` (target at most 50% of today's).
  - All tests pass per crate.
- **Priority / size:** P1 / L
- **Extends:** G11/L6
- **Compares:** —

### EA03-14: Menus are written twice (header and macOS native), plus ribbon and palette tables
- **Status:** 3
- **Evidence:**
  - `app/native_menu.rs:1-11` describes "The menus as data … the same items as the header's menus (`chrome/menus.rs`)". `chrome/menus.rs` (933 lines) draws them in immediate-mode code.
  - The crate CLAUDE.md says "a new header menu item needs its twin there".
  - The ribbon (`app/chrome/toolbar.rs`, 1,635) and 195 `Command::` uses (`app/command_palette.rs`) are a third and fourth description, tied by `every_ribbon_and_menu_command_can_be_run_from_the_palette` and `native_menu/tests.rs`.
- **Impact:** A menu change is two edits, and macOS drift is caught only by tests someone wrote for that item.
- **Recommendation:** Render the header menus from the same `MenuNode` data `native_menus()` builds; keep the egui drawing as one renderer.
- **Acceptance:**
  - `chrome/menus.rs` has no hand-written item list.
  - A test asserts the header and native menus list the same commands in the same order.
- **Priority / size:** P3 / M
- **Extends:** NEW (V16 spirit)
- **Compares:** Unity's `[MenuItem]` and Unreal's `UICommandList` declare once and render everywhere.

### EA03-15: Each studio has its own document model: tab per file, a single tab with a hidden list, single document, or follows the selection
- **Status:** 3
- **Evidence:**
  - Scripts open one tab per file (`Pane::Script(id)`).
  - Material, Behavior Tree, Dialogue and Data Table are one singleton `Pane` each, with a document list inside (`layout.rs:354-367`; `material_editor.rs:246-247` `documents` and `current`).
  - The Model and Tree studios hold one document (`crates/editor-model-studio/src/lib.rs:834`, `tree_studio.rs:187`).
  - Animation and the Character Studio tab follow the selection.
- **Impact:** You can't put two materials or two dialogues side by side. A tab's title doesn't say which file is open or whether it's dirty. Recent tabs (CW2.7) can't restore them.
- **Recommendation:** Add `Pane::Document { kind, path }` for file editors, reusing an open tab (CW3.2's rule). Keep follow-selection tabs for Animation and the face tab. Do this after EA03-5, which makes it mostly mechanical.
- **Acceptance:**
  - Two materials are open side by side, each tab shows `name*` when dirty, and closing the editor and reopening restores both.
  - A test per kind.
- **Priority / size:** P2 / L
- **Extends:** CW3.2, CW2.7 follow-up
- **Compares:** Unreal opens one asset editor tab per asset. Godot opens one tab per scene and script.

### EA03-16: No single "open this file" action; Ctrl+K only opens materials and data tables
- **Status:** 2
- **Evidence:**
  - `open_target` opens materials and data tables; every other asset is only revealed in the Assets panel (`app/command_palette.rs:1570-1582`).
  - Assets double-click *places* the asset (`asset_browser/panel.rs:1495`), and editing goes through per-kind menu actions (`app/chrome/panes.rs:419-424`: material, model, tree).
  - The Explorer has its one open action (`app/open.rs:13-55`). CW3.2 planned `OpenTarget` for "Script, Model, Animation, Material, UiGui, Graph, Instance".
  - There are 49 `open_*` functions in `app/`.
- **Impact:** Ctrl+K "Guard.behaviortree.json" or a `.sequence.json` or `.axtree` doesn't open it. Discoverability depends on knowing each file's right-click item.
- **Recommendation:** Add `EditorApp::open_path(path)` that picks the studio by extension (via EA03-5's `opens(path)`). Route Ctrl+K, Assets' "Open" (a menu item and Enter), Find References and openers through it. Keep double-click = place, as now (Roblox convention).
- **Acceptance:** A table test: for each editable extension (`.lua`, `.blocks.json`, `.material.json`, `.data.json`, `.behaviortree.json`, `.dialogue.json`, `.anim.json`, `.statemachine.json`, `.sequence.json`, `.axtree`, `.glb`, `.uigraph.json`), Ctrl+K's pick opens the right tab.
- **Priority / size:** P2 / S–M
- **Extends:** CW3.2 follow-up
- **Compares:** Unity, Unreal and Godot open any asset from search with Enter.

### EA03-17: Accessibility gaps: no keyboard way between panels; block and graph canvases are invisible to screen readers
- **Status:** 2
- **Evidence:**
  - None of the 106 `Action`s moves focus between dock panels or tabs (`editor-tools/src/shortcuts.rs`, no Ctrl+Tab or F6). The only `Key::Tab` uses are text conventions (4 sites).
  - AccessKit is on (`Cargo.toml:86`, the `accesskit` feature), and rows and chips are labeled (V26, `editor-kit/src/widgets.rs:127-1759`).
  - No `widget_info` in `block_editor/` or `crates/editor-node-graph/src/` (search). Explorer, Properties, Assets and the start screen are covered.
  - The good parts already exist: UI scale (`editor-kit/src/theme.rs:1627`), Reduce motion and Increase contrast (`theme.rs:613-616`), Explorer keys (V6), focus tooltips (V25).
- **Impact:** A keyboard-only user can't reach Properties from the Explorer except by tabbing through every control. Screen-reader users get nothing from the Blocks palette, though the Code view is an accessible alternative.
- **Recommendation:**
  - Add `Action::NextPanel` / `PreviousPanel` (F6 / Shift+F6) and `NextTab` / `PreviousTab` (Ctrl+Tab / Ctrl+Shift+Tab, within the focused dock node). Focus lands on the panel's first focusable control.
  - Label palette blocks with role Button and their sentence. Label graph nodes with their title and pins in the AccessKit tree.
- **Acceptance:**
  - Test: from the Explorer, F6 reaches Properties' filter field.
  - An AccessKit-tree test asserts every palette block has a label.
  - Both shortcuts are listed in Settings ▸ Shortcuts.
- **Priority / size:** P2 / M
- **Extends:** V6, V25, V26 follow-up
- **Compares:** Visual Studio and Unity use Ctrl+Tab; Windows apps use F6 between panes.

### EA03-18: Two things are called "Character Studio"
- **Status:** 3
- **Evidence:**
  - `docs/editor/character-studio.md:3` says "Character Studio has two places".
  - The workspace (`character_workspace.rs`, from the start screen) and the Game Editor's face tab (`character_studio.rs`; View ▸ Character Studio and Ctrl+K "Character Studio", `docs/editor/character-studio.md:57`) do different jobs with different UIs.
- **Impact:** Search, menus and guides point to two different tools under one name. A beginner opening View ▸ Character Studio expects the body editor and gets a face rig tab.
- **Recommendation:** Rename the tab to "Face" (or "Face Studio"). Keep "Edit in Character Studio" for the workspace round trip.
- **Acceptance:**
  - Ctrl+K "Character Studio" yields only the workspace, and "Face" yields the tab.
  - The docs, guides and `Pane` label are updated.
- **Priority / size:** P3 / S
- **Extends:** NEW (route to the naming thread for wording)
- **Compares:** —

### EA03-19: The editor's steering file is a 16 KB file map, against the repo's own rule
- **Status:** 3
- **Evidence:**
  - Root `CLAUDE.md:9` says "Keep each crate `CLAUDE.md` under 10 lines: what the crate is, which topic file to open, and local constraints".
  - `crates/editor/CLAUDE.md` is 16,436 bytes in 6 lines.
  - `docs/research/usability/refactoring.md` ("Duplication and coupling") found it is "where most merge conflicts come from" and listed moving the map as a follow-up. It is still in place and has grown from about 10,000 characters.
- **Impact:** Every agent loads 16 KB on entering the crate. The constant churn causes merge conflicts between parallel threads.
- **Recommendation:** Move the file map to `docs/editor/code-map.md`, grouped by studio. Keep CLAUDE.md to the constraints (theme tokens, `EditorApp::change`, the 260-point column, egui input-closure deadlock, `test_context`).
- **Acceptance:** `crates/editor/CLAUDE.md` is at most 10 lines and 2 KB, and `scripts/check-wiki.py` (or a new check) warns over 2 KB.
- **Priority / size:** P2 / S
- **Extends:** Phase 6 (#191) follow-up
- **Compares:** —

### EA03-20: Files split in Phase 6 have regrown, and nothing warns
- **Status:** 6 (no guard)
- **Evidence:** Phase 6 sizes (`refactoring.md` R12, R15) against today:
  - `block_editor.rs`: 2,252 → 3,984
  - `app.rs`: 1,909 → 2,665
  - `viewport.rs`: 1,823 → 2,313
  - `explorer.rs`: 1,680 → 1,981
  - `editor-toolbox/src/lib.rs`: 2,239 → 2,536

  There's no size check in `scripts/`.
- **Impact:** Oversized modules come back after each refactor.
- **Recommendation:** A local check script lists non-test `.rs` files over 2,500 lines that aren't on an allow-list (generated tables per R8–R11), run with the wiki check.
- **Acceptance:** The script exists, the allow-list is documented in `docs/architecture/crates.md`, and today's offenders are either split or allow-listed with a reason.
- **Priority / size:** P3 / S
- **Extends:** Phase 6 (#191)
- **Compares:** —

## Outdated docs

| Doc | Says | Code |
|---|---|---|
| `wiki/Editor/Editor-Architecture.md:17` | "eframe/egui 0.32 app (168k lines, one crate)" | `Cargo.toml:86` eframe 0.36 (the page's own line about M12 says 0.36); 218,559 non-test lines in `crates/editor` |
| `wiki/Editor/Editor-Architecture.md:36`, `:94` | `EditorApp` has 109 / ~118 fields; "about 50k more are in its sub-crates" | 188 fields (`crates/editor/src/app.rs:224` to about `:670`); sub-crates total about 63k lines with tests |
| `wiki/Editor/Editor-Architecture.md:85` | "open items include drawing only visible Explorer rows (V7) and a bounded Console log (V8)" | Done (`docs/research/performance-initiative/matrix.md` Phase 15: "Explorer and Console visible rows only, 1, V7, V8 (#73)") |
| `wiki/Editor/Editor-Architecture.md:90` | "956 tests" | About 1,685 `#[test]` in `crates/editor/src` alone |
| `wiki/Editor/Editor-Architecture.md:55` | "a shortcut table (every shortcut one `Action` with a context)" | Bypasses in Character Studio, code tabs and Model Studio rig (EA03-6) |
| `docs/research/competitive-development-roadmap.md:71` | G11 "Implemented for every planned move" | L6's `EditorContext` doesn't exist and the core crate grew 168k → 218k (EA03-13) |
| `crates/editor/src/app/documents.rs:1-9` | "the one list … a new editor is added in one place" | `app/files.rs:230-236` keeps a second list; Tree Studio is only in that one (EA03-3) |
| `crates/editor/CLAUDE.md` | (violates) root `CLAUDE.md:9` "under 10 lines" | 16,436 bytes (EA03-19) |
| `wiki/Editor/Specialized-Editors.md` "Shared pieces" | "Preview canvases (`animation::preview::Canvas`)" | Lives in `crates/editor-tools/src/preview.rs` (re-exported); and Model Studio, Object Viewer, Effect and Character views don't share its camera (EA03-7) |
| `docs/research/cohesion-pass.md` CW3.1, CW3.2 | Plan a `Document` trait and `OpenTarget` covering Model, Animation, Material, UiGui and Graph | A hand-written list (`documents.rs`) and an Explorer-only open action (`app/open.rs`); no status note says what's left (EA03-5, EA03-16) |

## Deliberately not recommended

- **One global undo stack for everything (Unity/Unreal style).** File documents (graphs, tables, materials, models) have their own save and revert. Merging them into the world's transaction list would mix world steps with file edits and complicate "Don't Save". Per-document histories with focus routing (Godot's model, EA03-1) fix the real problem.
- **Replacing egui or egui_dock, or a retained-mode UI rewrite.** No evidence that it's needed. The problems are in the app layer, not the toolkit.
- **Forcing the Character Studio's 110-point drag rule onto Properties.** Paul's rule was for character sliders. Properties edits engineering values where DragValue's precision and typing matter. The inconsistency is intentional.
- **A prefab isolation mode (Unity's Prefab Mode).** Linked copies with Apply, Revert, Unpack, variants and nesting already exist (`docs/editor/assets.md`) and match Roblox Packages. Revisit only if users ask for editing a prefab without a copy in the scene.
- **Merging BlockScript and NodeGraph IRs, a second workspace system, and guided tours.** Already rejected by ADR-0024, the usability audit's "Not planned" list and R§6.
- **Changing Assets' double-click from Place to Open.** Roblox's Toolbox convention is deliberate. EA03-16 adds Open through search, a menu item and Enter instead.
- **Moving the Model Studio to Scene-style keys by force.** Its Blender-like keys suit its users. EA03-7 makes one setting choose the scheme for every 3D view instead.
