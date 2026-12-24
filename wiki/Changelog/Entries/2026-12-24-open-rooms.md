---
date: 2026-12-24
history: Floor plan rooms open to the sky, finishes under sloping wall tops: Splines-and-Procedural notes
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Floor plans: rooms open to the sky** (PlanRoom `HasRoof`; `Layout::roof_outlines`; Paul 2026-12-23). A room with `HasRoof` false is under no roof, so walled yards and courtyards stay open. When the roofed spaces would join round a courtyard and close over it, each space keeps its own roof outline. Wall finishes now also run up under a sloping wall top (a wall with a `Rise`), through new `floor_plan/wall_sides/relief.rs` `sloped_top`.
