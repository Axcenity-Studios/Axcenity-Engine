---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **A dragged road point shares the ghost colours and shows clearance** (`editor/src/viewport/road.rs`, `app/road_ground_tests.rs`): `paint_reshaping` draws in `ghost::FITS` and `ghost::BLOCKED` instead of its own blue, a test proves a road dragged too low over another is refused with `Blocked::Clearance`, and the road segment bar is listed in `NOT_TOOL_MENUS` as a bar beside what it changes.
