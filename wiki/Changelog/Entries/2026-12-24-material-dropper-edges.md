---
date: 2026-12-24
---
- **Material dropper: rough edges from the hand test** (`editor` `app/material_dropper.rs`, `app/chrome/windows.rs`; `procedural` `paint_frame::room_sides`): one face on a floor plan wall covers only the side of the room under the mouse, in that room's wall colour (every room's side of a wall, painted or not, from `room_paint` on a copy of the plan with every room painted); a click that drops or picks up no longer selects what it hit, so a plan piece doesn't open the Floor Plan panel over it; Escape with a menu or popup open closes only that, not the tool. `docs/editor/building.md`.
