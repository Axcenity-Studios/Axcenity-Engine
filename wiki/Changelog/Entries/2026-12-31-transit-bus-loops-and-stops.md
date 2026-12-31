---
date: 2026-12-31
---
- **Transit: bus stops clear of crossings, loops on the Add stops card** (procedural `transit::kerb_spots` now returns the other side as an `Option`, `in_the_way`, `LineRoute::notes`, `StopInfo::street`; `road_route.rs` `TURN_ROUND_COST` 2 km; `buses.rs` "Circle via" headsigns, next stop outside, no DrivePrompt; editor `app/transit_ends.rs`, `LineView::preview`): from the town block walk, where three of four stops' other sides stood in a crossing or the road, Turn back spun in the stubs past the block's corners, Loop was hidden under More options and kept every other side, the headsign read "to Loop via Stop 2" and a rider was offered "Drive · City Bus".
