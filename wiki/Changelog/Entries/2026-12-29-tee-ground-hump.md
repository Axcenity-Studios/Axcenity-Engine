---
date: 2026-12-29
---
- **No green hump through the asphalt in the middle of a T** (procedural `paths.rs` `PavedBeside::grade`, found by the roads thread on a Street T): just past the main road's edge the side street's line is all but at the main road's height, and bending the side street's ground to the main road's slope divided float rounding by what was left (about 5e-7), lifting one ground sample 1.7 units through the asphalt. The share is now held to 4 (`MOST_OWN`) for one bigger road too, as it already was where several meet. `docs/architecture/splines.md`.
