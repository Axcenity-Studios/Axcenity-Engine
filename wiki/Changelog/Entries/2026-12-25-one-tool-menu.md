---
date: 2026-12-25
history: Every tool menu over the Scene view is the same movable, dockable panel
pages: Editor/Editor-Architecture
by: Claude
---
- **One kind of tool menu** (`editor` `app/tool_panel.rs` `EditorApp::tool_menu`; `layout.rs` `MenuPlace`, `Layout::menus`, `dock_at`, `Pane::TOOL_MENUS`): the building tools' settings, the Sketch, Floor Plan, Physics Drop and Section menus share one header (name to drag, Dock, ×), a resizable right edge and drop-onto-a-panel docking (Paul: "make it to where all menus are alike there aren't any special menus"). Each docks as its own tab (Tool Options, Sketch, Floor Plan, Physics Drop, Section; View > Panels > Tool Menus), and its place, width and closed state are saved with the layout. `tool_panel_tests.rs` fails on a new `egui::Area` or `egui::Window` that isn't the shared menu or listed with a reason. The Lighting tool has no menu (its light bar is `app/lights.rs`). `docs/editor/shell.md`.
