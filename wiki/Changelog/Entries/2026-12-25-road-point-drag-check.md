---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Road point drags keep to buildable shapes** (`editor` `app/road_reshape.rs` `ReshapeCheck`, `viewport/road.rs` `Reshaping`, `splines::built_by_road_of`): a dragged road point skips the road's own pieces under the mouse, the road's strip is drawn blue or red with the reason while it's dragged (the legs' climb, then `procedural::road_shape::check`), and letting go while red puts the point back with no undo step.
