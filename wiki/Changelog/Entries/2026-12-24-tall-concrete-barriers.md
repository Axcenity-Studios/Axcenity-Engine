---
date: 2026-12-24
---
- **Tall F-shape and constant-slope barriers** (`procedural` `road_props/jersey.rs`): `Enum.TerrainPathBarrier.FShape` (precast 1070 mm F-shape, its slope breaking at 255 mm, in 6.1 m pinned segments) and `ConstantSlope` (1070 mm, one 10.8° plane up each face, cast in place with sawn joints every 6.1 m). The Jersey code now lays any `jersey::Shape` (outline, segment, joint, precast or not); crash cushions work at their ends too. Roads panel tiles Tall F-shape and Single slope. Behaviour: `docs/architecture/splines.md`.
