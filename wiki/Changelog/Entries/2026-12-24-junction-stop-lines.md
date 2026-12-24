---
date: 2026-12-24
history: Splines and procedural: where roads' stop lines stand, for signs
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Stop lines for signs** (procedural `junctions::stop_lines`, `StopLine`): each paved road's stop lines at its junctions, as `make_road` paints them (middle at the paint's top, the way traffic arrives, half width, whether it gives way), so stop signs and signals can stand by them. Painting them now goes through the same helpers. `docs/architecture/splines.md`, Junctions.
