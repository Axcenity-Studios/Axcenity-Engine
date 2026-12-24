---
date: 2026-12-24
---
- **Each variation of a scanned plant keeps its own simpler copies** (`assets` `model/lod.rs` `object_path`, `owner_of`; `Primitive::object` while reading, glTF and FBX; cinematic assets CA2; `docs/rendering/models.md`): a file's `_LOD1`/`_LOD2` copies go to the full object they're named for before falling back to material name. Paul's Megascans ginger plant has eight variations with one material, and all eight variations' copies went to the first (its LOD1 held 6,768 triangles instead of 1,704; the other seven had none). Found by importing the real download on the PC.
