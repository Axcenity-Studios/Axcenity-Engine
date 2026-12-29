---
date: 2026-12-29
---
- **Tool options at the top of Properties** (`editor` `app/tool_panel.rs` `EditorApp::tool_options_section`, `TOOL_OPTIONS`): the coordinator's one rule for every mode, tools in the bar at the bottom and their options in Properties. While Properties shows, a tool menu's rows (building tools, Sketch, Floor Plan, Physics Drop, Section, Lane Lines) are in a framed section at its top, with the selection's properties under it, instead of floating over the Scene View; a menu docked as its own tab stays there, and with Properties hidden it floats as before. Roads, Transit and Terrain join next. Floor plan editing: 106 clickables (was 125). Test `a_tools_options_are_at_the_top_of_properties_while_it_is_in_use`. `docs/editor/shell.md`.
