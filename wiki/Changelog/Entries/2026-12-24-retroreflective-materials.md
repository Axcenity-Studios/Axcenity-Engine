---
date: 2026-12-24
history: Retroreflective materials (sign sheeting, studs, reflectors) shine back at lamps beside the eye
pages: Roadmap/Known-Limitations
by: Claude
---
- **Retroreflection** (`render` `lighting.wgsl` `retro_lobe`, `retroreflected`; `renderer/lighting.rs` `retroreflection_uniform`, in `MapsUniform::levels.y`): one value, 0 to 1, from a material file's `retroreflection`, a glTF material's `extras.axcenity_retroreflection` (written back by `mesh_edit`'s glb writer, kept in cooked models) or a road piece's `roads::Piece::retroreflection`. Standard shading adds a narrow lobe straight back toward each lamp (about 3° to a third, 120 times a white matte surface's light at its peak) and a tenth of it for the sun, on the geometric normal. Details: `docs/rendering/retroreflection.md`.
