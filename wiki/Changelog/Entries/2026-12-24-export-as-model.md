---
date: 2026-12-24
history: Supported formats lists what Export as Model writes
pages: Asset-Pipeline/Supported-Formats
by: Claude
---
- **Export as Model** (architecture plan stage 4, "buildings out"; `mesh_edit` `scene_export.rs` `export_glb`, `export_obj`; editor `app/export_model.rs`): File ▸ Export as Model writes the selection, a whole building or the world as `.glb` or `.obj` + `.mtl`, in metres (1 unit = 0.35 m) or engine units, set on the origin unless its place is kept, with one material per look and textures inside the `.glb` or beside the `.obj`, every object named as in the Explorer. Assets whose licence limits sharing (from the toolbox's provenance, or an asset library) are listed before writing and can be left out; credits go to `<name> credits.txt`. Tests read the files back at the same size and names. **Decision:** no USD export yet; the glTF writer stays `mesh_edit::glb`, shared with Bake as Meshes. `docs/editor/export-model.md`.
