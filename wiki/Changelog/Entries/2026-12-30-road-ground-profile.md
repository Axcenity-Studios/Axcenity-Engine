---
date: 2026-12-30
history: Terrain page notes the height line and earthwork for drawing roads and tracks over the ground
pages: Engine-Systems/Terrain
by: Claude
---
- **A road's or track's height line over the ground, and the earth to move for it** (`terrain` `profile.rs`: `profile`, `ProfileAsk`, `Profile`, `earthwork`, `curve_for`): for Paul's ask that drawing roads and tracks "should allow for adjusting the terrain in the process". Given a drawn line, the steepest it may climb and the heights it must keep, `profile` gives heights that follow the ground where it's gentle enough and otherwise run at the steepest allowed, cutting and filling about evenly, rounded over a vertical curve (20 units for a road allowed 10%, 80 for track allowed 2%). `earthwork` is the grading to it, a strip with sloped sides as a `GradePlan`. Flat ground gives none. The road tool's "Shape the ground" wires it in. `docs/terrain.md`.
