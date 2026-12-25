---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Applying a side road no longer sinks the road it joins** (`procedural` `paths.rs` `road_line_held`, `PavedBeside::bigger`/`under_bigger`, `junctions::paved_beside`): with `FollowGround` a road read its height beside itself, where a side road's Apply levels the ground, and the side road's Apply also levelled the bigger road's own ground at its end height; together they sank a through road by up to about 1.6 units near the mouth (road check scene: ground up to 1.1 over its asphalt). Now a road's Apply leaves a bigger road's surface to it, and a point whose reading spots another road shapes takes the ground under itself instead. Test `applying_a_side_road_leaves_the_height_of_the_road_it_joins_alone` (moves 0.06 now).
