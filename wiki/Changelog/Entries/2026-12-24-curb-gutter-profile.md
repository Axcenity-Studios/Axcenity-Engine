---
date: 2026-12-24
history: Splines and procedural: curbs and gutter pans at street sizes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Curb and gutter at real sizes** (procedural `roads.rs` `curb_profile`, `paths.rs` `GUTTER`; from Paul's road hardware sheet): the gutter pan in front of a curb is 1.3 units (about 450 mm, was 1.5) and falls 0.1 (about 1 in 12, was 0.06) from its lip at the surface to the curb face, so a catch basin's grate fits in it and water runs to the curb. Apply sinks the ground under the pan a little below its foot, so no grass shows through at the curb. Roads' edges and junction corners now sweep one outline instead of two copies. `docs/architecture/splines.md`, Pieces.
