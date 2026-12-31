---
date: 2026-12-31
---
- **Parking lanes on a street, one switch** (`procedural` `parking_lanes.rs`, `roads::curb_side`; `editor` `road_panel::parking_width`, `parking_lanes_on_edit`): the town block walks looked for a parking lane and found none. `ParkingLanes` keeps a 2.4 m lane inside each gutter, set off by a solid line with a tick at each 6.1 m space, stopping 6 m short of a junction; lane lines, lane middles and bike lanes now reach only to it. The editor's **Parking lanes** switch (Roads panel and Properties) widens the street by both lanes in the same undo step, so its travel lanes keep their width. `docs/architecture/splines.md`.
