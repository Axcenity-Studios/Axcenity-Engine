---
date: 2026-12-25
history: Terrain page notes the Coast tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Coasts: beaches, cliffs and quays along a waterline** (`terrain` `coast.rs` `Coast`, `Shore`, `CoastPlan`, `plan`, `write`, `apply`; `editor` `app/terrain/coasts.rs`, `terrain_studio/coast.rs`): click along the water's edge and the ground across it gets a beach's even slope (sand painted in patches over its top), a cliff's steep face over a scree of fallen rock, its top rising and falling and its edge wandering along it, coming down at its ends (built up to its top and sloping gently back, never cutting land that's higher, rock painted on the face) or a quay's level apron over deep water, sloping back to the land past it. The water's side is read from the ground, so the line can be drawn either way. One undo step, blue preview first, red with the reason. `docs/terrain.md`.
