---
date: 2026-12-24
---
- **Street kit transit stop** (`procedural` `street_kit/transit.rs`): BusShelter, BusStopSign, ArrivalSign and BusStopPad join `street_kit::KIT` (group "Transit stop"). Lit faces (the map case's posters, the arrival sign's lights) are Neon so they glow at night; lettering is geometry from `stencil::letters`. Benches and bins standing on their own stay with the sidewalk kit (`streetscape`). `shapes::block` (a box between two corners) is now shared by the kit's files. `docs/architecture/splines.md`.
