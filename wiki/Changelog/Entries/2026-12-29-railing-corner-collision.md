---
date: 2026-12-29
history: Floor plans: railings stop people at their line
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Railings collide as railings** (reported by the balconies work, PR 1997): a floor plan railing's rails were swept round its corners as one model, and a MeshPart collides as its model's hull, so a porch's or turning stair's railing collided as a box over everything inside its corners and characters stood on its bottom rail. Rails are now cut where they turn into pieces straight on the plan (`sweeps::straight_pieces`, at most `STRAY` 0.1 off straight), mitred where they meet as the one sweep was. Characters also walked through every railing, their wall rays passing between balusters: an unseen `RailGuard` wall now stands under each stretch of handrail (none in a breakable plan, whose railings give way to a push). Tests: `gameplay` `a_railing_round_a_porch_corner_stops_a_character_on_the_deck`, `a_character_walks_up_to_a_plan_railing_and_no_further`; `a_railing_round_corners_is_cut_into_straight_pieces_with_a_guard_under_each_stretch`, `a_breakable_plans_railings_have_no_guards`. `docs/editor/floor-plans.md`.
