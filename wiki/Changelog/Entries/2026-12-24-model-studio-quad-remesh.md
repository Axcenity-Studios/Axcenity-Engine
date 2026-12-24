---
date: 2026-12-24
---
- **Model Studio Quad Remesh** (new `mesh_edit` `quad_remesh.rs` `quad_remesh`, `MIN_QUADS`, `MAX_QUADS`; `editor-model-studio` `quad_remesh.rs`; Paul 2026-12-24, tool comparison stage 8; `docs/editor/model-studio.md` Sculpting, Detail): automatic retopology in Sculpt mode's Detail section. The active object becomes about a face count of quads (24 to 200,000), all four-sided and even, on its surface, as one undo step: meshoptimizer for a dense mesh, Live detail's split and merge to an even size, squarest triangle pairs, a Catmull-Clark split into quads, then relaxed onto the first mesh. Even edges, not loops that follow creases. Retopology by hand stays Blender's.
