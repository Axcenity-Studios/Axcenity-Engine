---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Breaking a road keeps its lane line changes on each part** (`editor/src/app/road_segments.rs`): Break segment splits a road's `LineMarkings` with `lane_lines::split`, so each part keeps the changes on its own stretches, and an opened closed road counts them from its new start.
