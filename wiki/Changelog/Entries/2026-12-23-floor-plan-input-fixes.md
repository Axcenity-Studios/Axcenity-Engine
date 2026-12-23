---
date: 2026-12-23
by: Claude
---
- **Floor plans: window ends stop at corners, the length box leaves the camera keys alone, wall angles** (Paul 2026-12-23 hand test; `procedural` `Plan::opening_room`, editor `viewport/typed_line.rs`). Dragging a window's or door's end past a corner no longer moves the whole opening: the drag is clamped to the room `Plan::hole` leaves off the corner walls, so the hole never shifts under it. The typed length box starts only on a digit, `.` or `-` and takes only what a length needs, so W/A/S/D/Q/E always move the camera, and nothing is typed while the right mouse button is held. While a wall or railing is drawn its ghost line shows its angle to the one before (or the plan's X axis), and `12<90` places one 12 long at 90°. `typed_line` is shared so other line-drawing tools (roads) can use the same box.
