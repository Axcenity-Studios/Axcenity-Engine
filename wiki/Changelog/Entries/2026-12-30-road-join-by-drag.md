---
date: 2026-12-30
---
- **Join two roads by dragging one's end onto the other's** (`editor` `app/road_join_drag.rs`, `roads::joinable`, `viewport/road.rs` `join_end_near`, `paint_join_ends`): Paul dragged one road's end next to another's and nothing caught it. A dragged end now shows rings on the ends it can join, snaps within 18 points, and letting go takes the other road in (`take_in`) in the same undo step as the move. The tracks' gap button now works for roads of one kind too. A dragged ground point stays on the ground as its road reads it, so it no longer read "-1.19 under the ground" and dipped the road into a cut. `docs/architecture/splines.md`.
