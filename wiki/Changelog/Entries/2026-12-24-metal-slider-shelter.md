---
date: 2026-12-24
by: Claude
---
- **Old-world physics test follows the wind shelter** (player `physics_tests.rs`): `a_world_saved_before_physical_properties_simulates_the_same` had failed since climate stage 4 (PR #807, found by bisecting main between 2026-12-01 and 2026-12-08). MetalSlider lies 13 units downwind of the test world's Ramp, which now keeps some of the wind off it, so it slides 0.11 units less. That's meant, so its expected place is the sheltered one. With the Ramp taken away it ends exactly where the pre-Phase 34 engine put it, so the material upgrade still simulates the same, and without the upgrade it ends 0.19 away, so the test still catches a missing upgrade.
