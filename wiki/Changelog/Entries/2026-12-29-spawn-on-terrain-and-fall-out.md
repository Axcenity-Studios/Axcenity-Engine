---
date: 2026-12-29
---
- **Characters stand on Terrain at Play, and fall out of the world** (`script` `players.rs` `load_character`, `gameplay` `health.rs` `fall_out`): with no SpawnPoint the character now stands on the ground of any Terrain over the origin (`on_ground`, as SpawnPoints already did), instead of inside it, falling through and on for ever until its far-off position tore it apart. A Model with a Health whose every part is below `Players.FallOutHeight` (-500, or 100 under the lowest Terrain's bottom if lower) gets Health 0, so a player's character respawns after RespawnTime. `docs/scripting/api-character.md`.
