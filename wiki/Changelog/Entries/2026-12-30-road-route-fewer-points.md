---
date: 2026-12-30
---
- **A finished route has only the points its shape needs** (`editor` `app/road_route.rs` `points_along`, `smoothing_for`; `viewport/segment_bar.rs` `route_buttons`): the built metro route had about a dozen points on one gentle curve, as Paul's curved track had. Now one point per 30° of bend, none along a straight (over uneven ground none more than 150 units apart), the rule curved track drawing takes in the transit work. A bend's point beside a long straight gets long Catmull-Rom handles from its far neighbour and kinks the curve, so each point's `Smoothing` makes its bend-side handles a circle's (4/3 tan(θ/4) of the radius). The route's card stands beside the route, and Build this route is the primary button. `docs/architecture/splines.md`.
