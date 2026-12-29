---
date: 2026-12-29
---
- **Walking and driving aboard a docked ferry** (`procedural` `ferry/solid.rs`, `ferry/slip.rs`, `ferry/placed.rs`, `ferry/hull.rs`): a Ferry put within 30 m of a FerrySlip's berth docks there, end on to the ramp with that end's ramp let down, and both now collide as their own convex pieces (car deck, casings, stair steps, passenger deck, lounge walls and roof, lift houses, railings, raised ramps; the slip's approach, ramp and apron). A person walks from the quay into the lounge and a car rests on the car deck (`player` `ferry_tests.rs`). **Decision:** the solid is a part with pieces and no faces, so the model never collides as one hull round the ship; seats, tables and the wheelhouse stay walk-through. `docs/editor/ferries.md`.
