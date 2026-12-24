---
date: 2026-12-24
by: Claude
---
- **Character Studio: choosing a view stops a feature's framing glide** (`character_workspace.rs` `focus`). A click on a feature frames it over a quarter of a second; a view chosen during that glide (a view chip, or a page that frames the face) was overridden by it, and the camera slid back onto the feature. On a fast machine the test `the_body_s_parts_are_lit_and_picked_on_the_character` chose Full Body right after its click on the stomach, saw the stomach's framing and picked the stomach where the hips were (it failed in release builds and passed in slower debug ones). New test: `a_view_chosen_while_a_feature_is_framed_stops_the_framing`.
