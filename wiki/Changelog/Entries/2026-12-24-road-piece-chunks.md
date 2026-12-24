---
date: 2026-12-24
history: Splines and procedural: long roads cut into stretches for far copies
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Roads in stretches** (procedural `roads.rs` `chunks`; asked for by the roadside barriers work): far copies of a model switch in by how big its bounding ball looks, and a road-long piece always looked near, so curbs, paint, rails and bridges never got theirs. A road at least 128 units long now has each piece cut across into stretches 64 to 128 units long (about 22 to 45 m), one MeshPart each with the piece's name. Triangles and collision pieces are cut where a stretch ends, so the stretches meet with no crack. `docs/architecture/splines.md`, Pieces.
