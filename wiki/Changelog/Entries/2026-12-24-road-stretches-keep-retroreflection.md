---
date: 2026-12-24
by: Claude
---
- **Roads: a long road's stretches keep their piece's retroreflection** (`procedural` `roads.rs` `chunks`). #1433 (stretches) and the retroreflective materials merged on their own, and together they didn't compile: the stretch's `Piece` didn't set the new field. Each stretch now carries the piece's retroreflection, so a cut road's shine doesn't drop to none.
