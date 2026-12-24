---
date: 2026-12-24
history: Supported formats lists USD among what Export as Model writes
pages: Asset-Pipeline/Supported-Formats
by: Claude
---
- **Export as Model writes USD** (architecture plan stage 4; `mesh_edit` `scene_export/usd.rs` `export_usda`, `convert::usd::pack_usdz`): a `.usdz` with its textures inside, or a `.usda` with a textures folder beside it, with `metersPerUnit`, Y up, the Explorer's tree as `Xform`s and `Mesh`es, one `UsdPreviewSurface` material per look and a `GeomSubset` per look on parts with several. **Decision:** the `.usda` is written as text in `mesh_edit` (no USD library in a crate the player may link); packing uses `openusd`'s USDZ writer (MIT) in the editor-only `convert` crate, which the import already uses. Tests read both files back through the USD importer at the same size and names. `docs/editor/export-model.md`.
