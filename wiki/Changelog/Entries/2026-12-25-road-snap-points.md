---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Road snapping to every point** (`editor` `viewport/road_draw.rs` `snap_to_roads_within`, `targets_on`; `viewport/road.rs` `CATCH`, `HOLD`): Paul found snapping "real finicky": it slid along a road and caught only ends. The tool now catches a road's points, stretch middles and crossings as well as its ends, within 14 points on screen, holds what it caught, labels it at the mouse, and Shift turns every snap off. Roads panel: Road points switch.
