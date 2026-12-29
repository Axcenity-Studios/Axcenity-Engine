---
date: 2026-12-29
---
- **A line's trains run its route** (`procedural` `rail/train.rs`, `transit/timetable.rs`): `rail::train::make_on_route` makes a transit line's train's cars and runs them where the line's `LineTimetable` has that train, doors opening at each stop on its platform sides and the other cab leading on the way back. A Train placed by hand still runs by its own settings (`Drive::Own`). **Decision:** one runner for both, so a line's trains and a placed Train look and behave the same; the line's timetable is the only clock, read each frame, never synced. `docs/architecture/splines.md`.
