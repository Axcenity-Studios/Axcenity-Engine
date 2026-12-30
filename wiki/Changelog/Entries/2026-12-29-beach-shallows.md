---
date: 2026-12-29
history: Rendering page notes the shallows' light path through the water
pages: Engine-Systems/Rendering
by: Claude
---
- **Beach shallows show the sand; new coasts get sea-green water** (`render` `water.wgsl` `WATER_IOR`, `terrain.wgsl` `terrain_shore`; editor `coasts.rs` `coastal_water`): what's under the water is dimmed by its path along the view bent going in (at most 1.5 times the depth), not the straight line along the view (4 to 6 times it at a beach's low angles, so the first metre read as dark as the deep); sand under water is soaked dark, not darkened again as standing water. The Coast tool gives a terrain's water the Coastal Sea preset's colour, depth tint, turbidity and clarity when all four are still the defaults, in the same undo step. `docs/rendering/water.md`, `docs/terrain.md`.
