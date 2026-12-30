---
date: 2026-12-30
by: Claude
---
- **A wall over a sideboard keeps the room's light** (`scene` `room_light.rs` `join_open_rooms`, `RAISED_JOINS_AT`, `RAISED_BY`): the weather field takes the top of what stands in a room for a floor of its own, and a sideboard's top along a furnished kitchen's wall (its walls 52% of its sides, one long side against the wall) stayed a room apart with no light, since only strips under half walls joined. The wall over it reads that strip's light 0.75 units out and drew black (about 5 lux against over 1,000 on the kitchen's other walls). A strip whose floor stands more than a unit over the room it opens into now joins it while its walls are under 80% of its sides. Test: scene `the_top_of_what_stands_against_a_wall_joins_the_room_round_it`. `docs/rendering/sky.md`.
