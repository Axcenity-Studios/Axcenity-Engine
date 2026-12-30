---
date: 2026-12-30
---
- **Coins and a Counter** (`Pickup` and `Counter` classes, `CounterGoal`/`CounterAtGoal` enums, `gameplay/src/pickups.rs` `PickupSystem`, editor `app/coins.rs`). The game jobs walk found that "collect ten coins and see the count" needed a script. A Pickup inside a part is collected on the server from `step_health` (first player in Players order whose character overlaps the part, `parts_in_part`), adds `Amount` to `Player.leaderstats.<Stat>`, hides the part and sparkles its emitters (`system::emit_particles`); the Counter's Total and ReachedBy are the server's, and each device writes its own Text. `pickups::start_over` is for the coming Play again.
