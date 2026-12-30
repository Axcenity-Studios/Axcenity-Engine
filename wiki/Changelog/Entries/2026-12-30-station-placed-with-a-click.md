---
date: 2026-12-30
---
- **Transit: a new station goes where it's clicked, never on top of another** (editor `app/station_place.rs`, `viewport/line_tool.rs` `paint_station_place`; procedural `transit::station_place`, `railway_within`): Insert ▸ Station and the Station buttons put the station on the railway nearest the camera, overlapping one already there. Now its platforms follow the pointer and a click places it on the selected track (or the one under the pointer), as near as it fits clear of the ends and just past any station in the way; away from every track it comes with a straight track of its own across the screen. Orange with why where it can't go. One undo step.
