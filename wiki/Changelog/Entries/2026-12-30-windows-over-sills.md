---
date: 2026-12-30
by: Claude
---
- **Rooms see their windows over a sill or a desk** (`scene` `weather/rooms.rs`, `room_light.rs` `join_open_rooms`): a room's sides were looked across only up to each cell's own ceiling, and under a window's sill or a desk that is what stands there, so the window over it was never seen. A furnished house's office found 3 units of its windows' 27 and its floor, furniture and a grey cube in it took no bounce; a plain room with a window 3 units over its floor took a 25th of the light it should. Now each cell's sides are looked across as high as the highest ceiling round it on the same floor, and a "room" that is mostly gaps (a window's strip, a desk's top) is joined to the room it opens into most while the two stay closed. The office now finds 22 units and takes six times the daylight; the cube's faces are 4 to 6 of 255 brighter, as ray traced GI gives them. Test: player `a_window_over_a_desk_lights_the_room`. `docs/rendering/sky.md`.
