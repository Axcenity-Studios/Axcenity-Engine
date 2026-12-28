---
date: 2026-12-25
history: Terrain page notes the Coast tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Coasts: beaches, cliffs and quays along a waterline** (`terrain` `coast.rs` `Coast`, `Shore`, `CoastPlan`, `plan`, `write`, `apply`; `editor` `app/terrain/coasts.rs`, `terrain_studio/coast.rs`): click along the water's edge and the ground across it gets a beach's even slope, a strip above the tide and a low dune (pale Beach Sand or Shingle painted over it, darker where wet and thinning out gradually up the dune; the layer is added in the same step if the terrain has none), a cliff's steep face over a scree of fallen rock with gullies, cracks and buttresses, beds with ledges in stretches, a broken top edge and blocks fallen into the water off its foot, its top rising and falling and its edge wandering along it, coming down at its ends (built up to its top and sloping gently back, never cutting land that's higher, rock painted on the face) or a quay's level apron over deep water, sloping back to the land past it. The water's side is read from the ground, so the line can be drawn either way. One undo step, blue preview first, red with the reason. `docs/terrain.md`.
- **The flood's waves calm over dry ground** (`scene` `terrain_water.rs` `WaterCache::flood_ground`): the terrain's flood gets a ground map per chunk as painted water has, so waves under a beach no longer poke up through the sand as foam. `docs/rendering/water.md`.
- **Wet beaches follow the waterline** (`render` terrain.wgsl `SHORE_EVEN_SLOPE`): on ground gentler than 1 in 3 a wet shore's ragged edge shrinks with the slope, so a beach's wet band no longer breaks up into blotches. `docs/terrain.md`.
