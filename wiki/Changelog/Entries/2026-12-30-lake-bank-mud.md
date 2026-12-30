---
date: 2026-12-30
history: Terrain page notes that layer rules can keep to the water or away from it
pages: Engine-Systems/Terrain
by: Claude
---
- **A new lake has a muddy bank, not a ring of rock** (`terrain` `materials.rs` `LayerRule::min_water`/`max_water`, `shore::WaterDistances`; `core` TerrainLayer `MinWaterDistance`, `MaxWaterDistance`, `WaterDistanceFade`; editor `terrain_studio/presets.rs` `BANK_MUD`, `Rule::SlopeAway`): a TerrainLayer's rule can now keep within some units of the terrain's water or back from it, its edges ragged with the rule's noise. New grassy terrains (Rolling Hills, Flatlands, Custom) start with a Bank Mud layer last, wet at the water and a few units wide with a wandering edge, and their Dirt and Rock keep 5 units back from water, so grass reaches down to the bank where a lake's dug sides were an even grey ring. Painted ground stays as painted. Every reader of the weights (drawing, grass, scatter, footsteps, scripts) sees the same bank, and painting water makes again only the chunks near it. A slope edge at 0° or 90° is open now, so a rule with `MinSlope` 0 covers dead-flat ground fully instead of half. `docs/terrain.md`.
