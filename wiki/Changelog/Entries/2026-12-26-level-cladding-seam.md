---
date: 2026-12-26
---
- **No seam in the brick between two levels** (`procedural` `floor_plan.rs` `Plan::on_walls_below`; `floor_plan/cladding.rs`): a level below's cladding stops 0.01 (`TOP_LIP`) under its walls' top so the tops don't flicker, and the level above's started at its walls' foot, so a 0.01 band with a lit ledge showed as a dotted line of light along the floor line (seen on the floor-plans sample in an awnings run). A level above's cladding and corner boards now start that much lower. Test `a_level_above_s_cladding_meets_the_level_below_s_with_no_seam`. `docs/editor/floor-plans.md`.
