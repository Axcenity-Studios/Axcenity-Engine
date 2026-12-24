---
date: 2026-12-24
history: Splines and procedural: roundabouts
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Roundabouts** (TerrainPath `Roundabout`; procedural `junctions.rs`, `roads.rs`; editor Draw Road tool's Roundabout mode): every road meeting a roundabout's ring gives way to it at a dashed give-way line, with its zebra crossing a car length behind. Corners now meet a curved road's edge where it really runs, and a ring keeps its outer curb where a road comes in across its first point. `docs/architecture/splines.md`, Where roads meet and Drawing roads.
