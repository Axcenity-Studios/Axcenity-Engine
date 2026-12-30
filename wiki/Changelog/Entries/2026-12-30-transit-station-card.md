---
date: 2026-12-30
---
- **Transit: a picked station or bus has its own card** (`editor/src/app/transit_station_card.rs`: `stops_at_station`, `station_card`, `start_moving_station`, `move_station_to`; procedural `transit::station_move`, `rail::station::moved_footprint`): a Station picked showed only its generic properties. Its card names it, lists the lines that stop there with their trains' wait (the line's StopTime, said to be every station's), and Move puts it on a track with Add stops' ghost and one undo step, the stops at it moved too. A bus line's "Bus N" gets the train card (`transit_train_card.rs` `vehicle_prefix`), and a click on a bus picks it (`viewport::input::line_train_model`).
