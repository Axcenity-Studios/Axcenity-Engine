---
date: 2026-12-25
---
- **Gantry signs** (`procedural` `road_props/gantry_signs.rs`): TerrainPath GantryLaneSignals hangs a lane control signal (760 mm black box, visor, green LED down arrow) under each gantry's bottom chord over every lane from `gantry_mounts`; GantryMessageBoard puts a front-access LED message board in front of the truss over each way's lanes, showing GantryMessage in amber 5 × 7 dot characters (`board_lines`: "/" between lines, three at most). Lit LEDs are Neon squares; dark ones aren't drawn. Roads panel rows Lane signals, Message board, Message. `docs/architecture/splines.md`.
