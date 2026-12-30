---
date: 2026-12-30
---
- **Platform steps from the street** (`procedural/src/rail/platforms/steps.rs`): each main-line platform has a 2 m gap in its back fence near the line's start with a flight of steps down to the ground behind it (colliding, one box a step), so a player who walks up from behind a station can get on; before, the 1.46 m back wall stopped them along its whole length (rider walk 2026-12-30). `rail::station_ways_in` gives each flight's top and foot.
