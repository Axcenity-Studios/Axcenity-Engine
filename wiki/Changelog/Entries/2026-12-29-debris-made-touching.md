---
date: 2026-12-29
history: Destruction: one break no longer runs on through everything touching it
pages: Engine-Systems/Physics
by: Claude
---

- **Pieces made touching break nothing** (`Physics::add_debris`): a shatter's pieces are made where the part was, touching what it touched, and thrown at the speed of what broke it, so they broke the breakable parts they were made touching, and those theirs: a radius 1.2 blast at a breakable porch's front broke 46 pieces of its railing, round both corners. For `MADE_TOUCHING_SECONDS` (0.1) a piece's contacts with the breakable parts its part touched (within `MADE_TOUCHING_GAP`, 0.02) break nothing; after that, or against anything else, hits break as before. The same blast now breaks the 11 pieces it reaches. Tests: physics `born_touching_tests.rs`; gameplay `a_blast_that_breaks_a_porch_railing_lets_people_through_what_broke`, `a_shot_through_one_pane_of_a_breakable_window_leaves_the_others`. `docs/architecture/fracture.md`.
