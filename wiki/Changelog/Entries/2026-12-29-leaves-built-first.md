---
date: 2026-12-29
---
- **Leaves built first, and not frosty meanwhile** (`render` `lit_pipelines.rs` `ShadingKind::build_rank`, `shader.wgsl` `lit_pixel`): the background builds the kinds that show most first (foliage, then skin, hair, cloth, toon), and a leaf lit as standard while its own lighting builds keeps its green: the standard path no longer greys it by its cluster's shade mask as if it were bark's weathering. Two stand-in tests now hold on a real GPU too, where the quiet builds also count. `docs/rendering/performance.md`.
