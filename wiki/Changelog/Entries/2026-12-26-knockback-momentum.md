---
date: 2026-12-26
---
- **Fix: a knockback no longer gathers speed** (`character` `lib.rs`): with momentum on (the default character's Natural preset), the interrupt's push was kept in the walk's momentum (`fall.run`), so it was pushed again every step and a stagger slid the character about 50 units. The step's push is now left out of the momentum it keeps; the push fades by itself as before. Test `a_knockback_with_momentum_goes_as_far_as_its_push_and_stops`.
