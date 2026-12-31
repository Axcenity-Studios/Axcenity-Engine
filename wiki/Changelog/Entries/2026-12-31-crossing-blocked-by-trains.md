---
date: 2026-12-31
---
- **Drawing a street says when stopped trains would block it** (`procedural` `rail_crossings/stopped.rs` `trains_stop_across`, `stopped_trains_block`; `editor` `app/road_stops_across.rs`): where a street crosses a railway within the span trains stopped at a station stand over (its platforms, widened to the longest train of the lines stopping there), the Draw Road card says so before the click, with how far Ctrl+M turns the leg to cross clear (3 m past the train's end); a street already drawn there gets a "Move it clear" button at the crossing, one undo step. **Decision:** never refused, as some real places are like that; one shared check, which the station tool uses for the same words. `docs/architecture/splines.md`.
