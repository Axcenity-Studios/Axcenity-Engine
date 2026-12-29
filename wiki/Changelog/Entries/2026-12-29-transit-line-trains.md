---
date: 2026-12-29
---
- **Transit lines run their own trains** (`procedural` `transit/service.rs`, `transit.rs` `stop_on`): `make_line_trains` makes each metro or train line's trains through the trains thread's `rail::train::make_on_route`, one `RouteRun` per train (the line's `LineTimetable`, train index, Metro or Regional stock, its Cars), so the editor's old "insert a Train to see one" note is gone. A TransitStop now finds its platforms from Station objects (`rail::station::stations_on`): the Station its Station property names, or the station on the railway nearest the stop within reach, so a line can call at many stations on one railway. `docs/editor/transit-lines.md`.
