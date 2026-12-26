---
date: 2026-12-26
---
- **Downspout heads no longer flicker against brick** (`procedural` `floor_plan/hoppers.rs`): under a flat roof's parapet scupper over a brick finish, a downspout head's back lay in one plane with the bricks' face, so the two flickered. Heads now stand a hair (0.006) off the wall's face. The roof sweep (`whole_sweep`) passes again.
