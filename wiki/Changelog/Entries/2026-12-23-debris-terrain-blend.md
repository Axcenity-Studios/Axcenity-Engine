---
date: 2026-12-23
---
- **Inserted rocks blend into the terrain** (`editor` `app/debris.rs` `terrain_blend`, `piece_properties`): a stone piece from Insert ▸ Nature ▸ Rocks and wood or the Debris Studio gets a `TerrainBlend` of a third of its height (0.05 to 0.75), so the ground's look climbs a boulder's foot but doesn't swallow a pebble; wood gets none. **Decision:** a part property set at insert, not a debris-wide rule, so it can be changed or cleared per rock like Blend into Terrain's. `docs/editor/debris.md`.
