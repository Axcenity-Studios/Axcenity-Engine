---
date: 2026-12-30
---
- **No buffer stops where two tracks meet end to end** (`procedural/src/rail/buffers.rs`, `rail_crossings.rs`, `transit/route.rs`): a railway's end that meets another railway's end, as a line's trains find their way from one onto the other (`route::ends_meet`), lays no buffer stop (`Crossed::joined`); two railways joined end to end had a stop each at the joint that the trains drove through.
