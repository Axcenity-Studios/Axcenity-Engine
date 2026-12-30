---
date: 2026-12-30
by: Claude
---
- **White balance only on a clear cast** (`render` `renderer/auto_exposure.rs` `balance_target`, `BALANCE_CLEAR`): `Lighting.AutoWhiteBalance` took its share of any warmth it metered, so a daylit room (0.42 stops warm along the warm-to-cool line from its wood and cream walls; overcast 0.19) was cooled and the white wall between two windows read blue-grey at noon. Now none of a cast under 0.5 stops is taken out, all of its share from 1 stop, rising smoothly between; the evening room by 2,700 K lamps (2.25) is put right as before. Tests: `white_balance_leaves_a_near_neutral_room_alone`, and the GPU test `white_balance_takes_out_the_lights_warmth_indoors_only` with a near-white day room. `docs/rendering/post.md`.
