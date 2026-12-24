---
date: 2026-12-24
by: Claude
---
- **Textures stand upright on part sides; built-in normal maps light the right way** (`render::mesh`, `mesh_edit` shapes, merge, cut and extrude, `procedural` `lined_up` and `lined_up_on_face`; found by the wall finishes work 2026-12-23). Sides ran V up the part while a texture's V runs down the picture, so pictures stood upside down; the built-in shapes' tangent w also pointed the bitangent down the picture, against the glTF convention model files and `placed_tangent` use, so OpenGL normal maps were lit upside down. **Decision:** every built-in face shows its picture unmirrored with V down the picture (sides: U right from outside; top U=+X V=+Z; bottom U=+X V=-Z) and stores glTF handedness; no project migration, so textured parts in old projects flip once. The wall finish maps (`assets/finishes/`), stored upside down to work round it, are upright again.
