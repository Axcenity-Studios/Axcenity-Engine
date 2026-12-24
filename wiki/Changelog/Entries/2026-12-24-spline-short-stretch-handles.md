---
date: 2026-12-24
---
- **Auto spline handles fit short stretches** (`core` `spline.rs`): an Auto point's handle is at most two thirds of the stretch on its side. A road drawn with ramps puts a point a few units from each end, and its plain Catmull-Rom handle was longer than that stretch, so the curve swung back on itself and the road (with its bridge or tunnel) refused to build. Evenly spaced points keep plain Catmull-Rom. `docs/architecture/splines.md`.
