---
date: 2026-12-25
---
- **Push and pull a room's walls** (`editor` `viewport/floor_plan/room_arrows.rs`, building tools plan step 5): a selected room shows an arrow on each of its walls; dragging one moves that wall out or in, the joined walls following as the Pull tool's wall side does (`plan_faces::side_moved`, now shared), a typed distance (Enter) moves it exactly that far, one "Move Room Wall" undo step, Escape puts it back.
