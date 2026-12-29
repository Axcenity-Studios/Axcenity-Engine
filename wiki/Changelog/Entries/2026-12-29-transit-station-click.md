---
date: 2026-12-29
---
- **Transit: a station click always does something** (`transit.rs` `station_click`, `rail/station.rs`, `editor/src/app/transit_steps.rs`, `transit_lines.rs`): found by Paul on a double track near its buffer stops, where a click added nothing. A 6-car station needs 140 m of platform and 10 m past each end, so the click was refused, and the ghost that says so hid as soon as the pointer moved a little (it was kept per half unit, for the spot first pointed at). Now the ghost follows the pointer; a click too near an end puts the station as near as it fits; a track too short for the line's trains offers shorter ones in the same click (`TooClose::TooShort`, `most_cars`, `use_trains`); and any refusal says why in a warning.
