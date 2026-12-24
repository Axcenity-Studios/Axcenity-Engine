---
date: 2026-12-24
history: Splines and procedural: Apply keeps junction corners at road level
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Apply at junctions** (procedural `paths.rs` `PavedBeside`, `junctions.rs` `paved_beside`; the editor's Apply sets it): applying a curbed road where it meets another used to raise the ground to its curb's top over the other road's asphalt and the rounded corners between them, burying them under a lip about 0.35 units high. Now the ground there is laid at the gutter's foot, so corners and the crossing road stay clear. `docs/architecture/splines.md`, Apply.
