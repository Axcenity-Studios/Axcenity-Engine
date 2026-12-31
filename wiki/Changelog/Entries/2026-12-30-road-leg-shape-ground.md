---
date: 2026-12-30
---
- **Draw a road or track up ground too steep for it** (`editor` `app/road_route_ground.rs` `LegShaping`; `viewport/road.rs` `LegShape`): Paul asked for the drawing tools to adjust the terrain instead of being so strict. A leg judged too steep now gets the ground shaped for it each time the mouse moves half a unit, its far end free to go down into a cut or up onto a bank (the same profile and earthwork as a finished route's). The card says how deep and how high, the ghost road lies on the shaped ground, and a click places the point in the cut. The earthwork is written inside the leg's own undo step (`write_leg_shaping` after `before` in `draw_road` and `carry_on`). `docs/architecture/splines.md`.
