---
date: 2026-12-29
history: Specialized editors (Tree Studio): the edge between two barks cuts across triangles
pages: Editor/Specialized-Editors
by: Claude
---
- **Smooth edge between a tree's two barks** (`procedural` `tree/mesher.rs` `split_upper`, `TreeMesh::cut`): the line where a tree's upper bark starts now cuts the triangles it crosses, instead of sending whole triangles to one bark or the other, which gave Paul's birch dark patches with stair-stepped sides and sawtooth tops. The Birch's dark foot reaches less far up (`ragged` 0.6, from 12% of its height) and ends in short teeth and flakes (`blend` 0.04). Generator version 43. A project's saved trees keep their recipe and model: Reset then Save in Tree Studio gives them the new bark. `docs/editor/building.md` (Tree Studio, Bark).
