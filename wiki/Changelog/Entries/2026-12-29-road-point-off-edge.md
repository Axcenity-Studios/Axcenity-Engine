---
date: 2026-12-29
---
- **A road point past the ground's edge is refused, and a refused click says why** (`editor` `viewport/road.rs` `Blocked::NothingUnder`, `RoadAction::Refused`, `too_close`): the editor walk drew a Street to a point past the Terrain's edge; the point went onto the plane at height 0 with nothing under it and no word, and the card then showed "Too steep: 85%" for the 0.6-unit leg from it to the mouse. A point with no terrain or part under it is refused once the world has a Terrain, a refused click puts its reason in the status line, and a leg shorter than half the road's width is neither judged nor placed. `docs/architecture/splines.md`.
