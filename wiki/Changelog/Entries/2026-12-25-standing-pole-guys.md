---
date: 2026-12-25
---
- **Standing utility poles get guy wires** (`procedural` `street_kit/standing.rs`, `street_kit/poles.rs`, `street_kit/wires.rs`, `lib.rs`): a pole standing on its own (the Street kit's, or a road's separate poles) is guyed as drawn poles are: at the ends of its line and where the line turns more than 12°, the guy pulling against the lines to an anchor on the ground. Moving a neighbouring pole guys it again; a pole strung to nothing has none. `docs/architecture/splines.md`.
