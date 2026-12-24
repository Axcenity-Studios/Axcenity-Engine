---
date: 2026-12-24
---
- **Floor plan room labels move** (`core` PlanRoom `LabelOffset`; editor `app/plan_sheet.rs` `RoomLabel::middle`, `app/plan_drawing.rs` label drag and right-click menu, `EditorApp::move_room_label`; `docs/editor/floor-plans.md`): a room's name and area drag anywhere in the plan drawing, snapping back near the room's middle; saved as an offset from the middle (so it follows the room), one undo step, Put Label in the Middle in the right-click menu.
