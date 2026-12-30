---
date: 2026-12-30
---
- **A dragged piece stops at its neighbour** (`editor-tools` `snapping::out_of_neighbours`, `editor` `placing.rs`, `app/back_to_wall.rs` `is_a_wall`). Left over from the bedroom click count: with Collisions off (the default) the 1-unit move grid put a nightstand let go 15 cm from the bed 12 cm into it. Now, with Surfaces on and the part over a floor, a snap that takes it into a solid, visible neighbour the mouse had it clear of moves it back level, flush on the mouse's side, the shorter way. Walls are left to the drawn-surface wall snap (a room's baseboard box would otherwise push pieces away from the wall); obstacles reaching less than 0.2 u above its foot (rugs) don't count. `docs/editor/transforms.md`.
