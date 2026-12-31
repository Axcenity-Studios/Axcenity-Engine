---
date: 2026-12-30
---
- **Shape the ground to fit a route that's too steep** (`editor` `app/road_route_ground.rs`; `viewport/segment_bar.rs` `route_buttons`): Paul asked for the road and track tools to adjust the terrain where they're too strict. A red "Too steep" route card now offers it, with the deepest cut and highest bank, from the terrain's road profile (`terrain::profile`, 92% of the kind's climb, ends kept) and its earthwork. The strip is levelled out to where the road reads the ground beside it (`paths::GROUND_READ`, now public), or the road would still read the old slope. Shown as a ground ghost first; built with the road in one undo step, kept as ground the road laid. `docs/architecture/splines.md`.
