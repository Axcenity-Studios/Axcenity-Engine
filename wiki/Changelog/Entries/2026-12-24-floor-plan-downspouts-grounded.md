---
date: 2026-12-24
by: Claude
---
- **Floor plans: downspouts tucked under the eaves, strapped, and splash blocks on the real ground** (Paul's 2026-12-24 roof edge audit and his eight-shape review; `procedural` `floor_plan/roof_edges.rs`, `floor_plan/grade.rs` `Grade::sample_on`, `obstacles.rs` `Obstacles::grounds`, `Obstacle::top_under`). A downspout now drops straight down past the fascia's foot before its 45° offset back to the wall, is 0.22 across (about 8 cm, was 0.3), stands 0.14 off the wall, is held by two or three `DownspoutStrap`s, and its outlet's mouth is 0.2 over the splash block. The ground a plan reaches down to (`Grade`: foundations, downspouts, splash blocks, porch steps) now counts anchored parts laid as ground under the floor, not only terrain, so on a baseplate (where the editor sets the floor a step up) splash blocks no longer float.
