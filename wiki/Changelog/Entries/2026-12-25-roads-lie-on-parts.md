---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Roads lie on the blocks they're drawn on** (`procedural` `part_tops.rs`, `paths::road_line_held`, `elevation::Held::on_part`): with FollowGround a point over an anchored, colliding Part whose top is over the terrain (and within 1 unit over the drawn point) takes that top, unsmoothed, and Apply leaves the terrain under it alone. Blocks come from `obstacles::Obstacle` (the box scatter rules keep off). The script `TerrainPath:Apply` now passes what holds each point up, as the editor's does, so it also leaves the ground under bridges alone.
