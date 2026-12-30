---
date: 2026-12-30
history: Roads: footpaths are grey gravel with loose stones along their edges, or packed earth or bark
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Path grounds** (`terrain_studio/presets.rs` `PATH_GRAVEL`, `PACKED_EARTH`, `BARK_MULCH`; `procedural/src/path_stones.rs`). A footpath's gravel read as warm beach sand, its stones too small to see. New footpaths paint Path Gravel instead: grey-buff angular gravel whose 5 to 20 mm stones show close up (Poly Haven Gravel Floor 02, CC0), with loose 20 to 50 mm stones along its edges. The Roads panel's Ground for a walked path also offers packed earth (Dirt Floor), bark mulch (Wood Chip Path), the older sandy gravel and dirt; the editor adds the layer to the terrain as needed and says when a terrain has no room for it. Paths saved before keep the Gravel layer. `docs/architecture/splines.md`, Path grounds and loose stones. [Splines and procedural](../../Engine-Systems/Splines-and-Procedural.md)
