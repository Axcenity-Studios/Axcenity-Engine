---
date: 2026-12-30
---
- **Riders stay aboard a moving train** (`character/src/collide.rs`, `procedural/src/rail/train.rs`): a train's cars have the `CarriesRiders` attribute, so the character controller carries what stands on them however far they went in one step; trains run by the clock, and after a slow frame a car had gone past `MAX_CARRY` (20 units), which still holds for other parts, and left its rider on the rails.
