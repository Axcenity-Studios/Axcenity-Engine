---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Lane Lines is a tool menu** (`editor` `app/lane_lines.rs`, `viewport/lane_lines.rs` `rows`; layout `Pane::LaneLines`): the picked lane line's choices moved from a bar floating beside the line onto the shared tool menu from PR 1680, so it moves by its name, docks as a tab and closes like Sketch, Floor Plan, Physics Drop and Section. Fixes `every_menu_over_the_scene_view_is_the_shared_tool_menu` on main after PR 1682.
