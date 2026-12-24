---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Check Overlaps, the interference check** (`physics` `overlaps.rs`; `editor` `app/overlaps.rs`; tool comparison stage 9, Paul's 2026-12-24 "match Revit, SketchUp, Fusion and ZBrush"): Shape ▸ Measure ▸ **Overlaps** lists the parts that go into each other (in the selection, or the whole Workspace), deepest first, from physics' own colliders; touching doesn't count and one generator's pieces aren't checked against each other. A click on a pair picks and frames both. `docs/editor/measure.md`.
