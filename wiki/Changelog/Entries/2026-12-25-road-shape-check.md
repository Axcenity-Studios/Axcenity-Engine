---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Road shape check** (`procedural` `road_shape::check`; `editor` `viewport/road.rs` `shape_blocked`): Paul asked that the road tools "not make crazy or invalid shapes". One check, for every road tool, marks each stretch of a road's line that climbs too steeply, bends tighter than half the road's width plus a unit, crosses itself, runs along inside another road, or meets another road at under 20° (`SHARPEST_MEETING`, the junction editing's limit). The Draw Road tool runs it on the curve its road will follow and blocks the stretch with the reason on its card.
