---
date: 2026-12-30
history: none
pages: none
by: Claude
---
- **What an edit makes again goes to the GPU in the frame that draws it** (scene `retained.rs` `DrawCache::replaced_meshes`, `TerrainCache::replaced_meshes`; render `Renderer::upload_at_once`, `ScenePipeline::upload_new`; editor `viewport.rs`): the meshes of Instances new or changed this frame (and of an undo's other World), not of everything made again for the assets or a host's first frame, up to `AT_ONCE_BUDGET` (8 ms) of uploads a frame, the rest left to the thread. Measured on lavapipe: a plus click on a T, 11 to 13 drawn meshes in 8 to 15 ms, all of them; redoing a town of six streets (106 MeshParts, 947,000 corners) took 60 ms all at once, 8 to 11 ms with the budget (28 meshes, the rest in the background). The editor always uploads in the background, and a road made again replaces its pieces with new MeshParts whose meshes the GPU hadn't seen: for a few frames the road showed only its asphalt and curbs, grass where its sidewalks and lines were, and an undo blanked both roads for a frame (found taking pictures of Paul's road complaints). `docs/editor/shell.md`, loading screen.
