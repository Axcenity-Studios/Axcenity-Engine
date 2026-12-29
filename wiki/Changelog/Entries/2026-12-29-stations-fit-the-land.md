---
date: 2026-12-29
history: Train stations fit a small scene
pages: Engine-Systems/Terrain
by: Claude
---
- **Train stations fit a small scene** (the layout thread's first-jobs walk could only place one station on either sample scene). A Station's platforms are as long as its line's train (`rail::station::platform_for`: 22.6 m a car and 4.4 m spare, 140 m for 6 cars, about 50 m for 2), the ghost and the click use that length, and the Transit panel's step 1 says when two stations won't fit the biggest land (`rail::station::two_stations_need`, the click's own rules: 10 m past each end, 30 m between) with **Use 2-car trains** (one undo step that shortens the line's Stations too) and **Make the land bigger** (a baseplate stretched, or a flat Terrain tile). The track is laid for the line's own speed, and the tightest curve now goes down to 25 m (TCRP Report 155's yard minimum; 73 m at 40 km/h) instead of 100 m; a curve too tight says the speed it suits (`rail::fastest_for`). `docs/editor/transit-lines.md`, `docs/architecture/splines.md`.
