---
date: 2026-12-31
---
- **A selected door slides by its dot** (`editor` `viewport/floor_plan.rs` `select_input`): in the beginner house walk a door dragged by its dot didn't move, nothing said, while a window did. A selected opening's Move arrows start at its dot, and a press a hair above it took the up arrow, which a sideways drag doesn't move. The dot now comes before the arrows, and an opening held at a corner shows "No room past the corner". The drag follows the mouse at the height of the dot: on the ground, a press on a door's dot met the ground far behind the wall, and the door went about three times as far as the mouse. `docs/editor/floor-plans.md`.
