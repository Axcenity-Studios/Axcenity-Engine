---
date: 2026-12-24
---
- **Room floors from the material picker** (editor `app/floor_plan_panel.rs` `floor_picker`, `set_room_floors`; `docs/editor/floor-plans.md`): the Finishes step's room box has a Floor row whose Change… opens the shared `material_picker` (PR 1442); one undo step for all selected rooms. Center Label is now one undo step for several rooms too, and showing a step without the picked tool goes back to Select.
