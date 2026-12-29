---
date: 2026-12-29
---
- **Place panel: a Building group of doors, windows, stairs, porches and roof pieces** (`editor` `app/place_building.rs` `PlanPick`, `EditorApp::arm_plan`): every door, window and opening preset, stair shape, porch kind and wall fixture, and the Floor Plan tools that place one thing, as tiles with the Floor Plan panel's own pictures; a click picks that Floor Plan tool with that choice (inserting a plan if none is being edited), so placing stays the tool's. Wall, Room and Draw Roof stay drawing tools. Gutter and Downspout get pictures of their own in the Floor Plan panel too (`plan_tool_icons::eaves`). `docs/editor/place.md`.
