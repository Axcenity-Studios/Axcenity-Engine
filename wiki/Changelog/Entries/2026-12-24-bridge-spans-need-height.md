---
date: 2026-12-24
---
- **Bridges only span what they cross** (`procedural` `elevation.rs`, `structures.rs`): a bridge's span now starts only where the road rises `BRIDGE_RISE` (6 units, about 2 m) over the ground somewhere along a stretch more than `BRIDGE_CLEAR` (3) up, and is at least `SHORTEST_SPAN` (12 units) long; Apply and the structures share the rule (`elevation::spans`). A road held just over 3 units above gently rolling ground used to become a long low bridge wherever the ground dipped (a steel girder deck ran 90 units on past its valley in the engine check); now it stays on its filled ramp. `docs/architecture/splines.md`, Apply and Structures.
