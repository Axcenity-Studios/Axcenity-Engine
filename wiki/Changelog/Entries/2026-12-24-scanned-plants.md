---
date: 2026-12-24
---
- **Scanned plants import right** (`assets` `model/maps.rs` `Packing::Ort`/`NormalTranslucency`, `JOINED_SUFFIXES`, `ModelMaterial::names_win`; `model/lod.rs` `is_billboard`, `MOST_LEVELS`; cinematic assets CA2, PR 3; `docs/rendering/models.md`): Megascans plants' `_ORT` (opacity R, roughness G, translucency B), `_B-O` and `_N-T` maps are read by name, and in glTF the name wins over the file's links (its Unreal glTF links ORT as occlusion and metallic-roughness). The leaf cuts out instead of blending, isn't metal, and takes its translucency from the map's average. `_LOD3`+ copies and billboard/impostor copies are read as copies and left out (a plant's billboard LOD3 was drawn as an extra part).
