---
date: 2026-12-23
history: Characters names collide.rs as the home of the collision sweep
pages: Engine-Systems/Characters
by: Claude
---
- **The character controller's `lib.rs` split into three more files** (`crates/character/src/`). `lib.rs` went from 2,551 lines to 1,684. Finding characters, the player's controller and a character's parts is now `find.rs`. Sweeping a move through the world (slices, steps, slides, ground, flying, riding platforms) is now `collide.rs`. Camera zoom, the camera's place and the eyes is now `look.rs`. The code moved as it was: only module headers, `use crate::*;` and `pub(crate)` on the moved private functions were added, and the public functions are re-exported from the crate root so every caller's path stays the same. No behaviour changed.
