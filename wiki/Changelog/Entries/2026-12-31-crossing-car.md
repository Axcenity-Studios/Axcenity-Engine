---
date: 2026-12-31
---
- **A sample car that stops for a closed level crossing** (`crates/samples/projects/level-crossing`, `crates/procedural/src/rail_crossings.rs`, `crossing_gates.rs`). A level crossing's moving parts carry `CrossingStopLine` (the middle of their lanes' stop line, `Signal::stop_line`) beside `CrossingClosed`. The new `level-crossing` sample (a Street across a Railway on a floor, a Train running back and forth, the vehicle sample's AutoCar) drives itself with `crossing-car.server.lua`: it eases to a stop 1 unit short of the line while the crossing is closed, waits, goes on once it opens, and never stops on the tracks once past the line. Player tests `level_crossing_car_tests.rs` run the game on the shared clock moved frame by frame. `docs/architecture/splines.md`.
