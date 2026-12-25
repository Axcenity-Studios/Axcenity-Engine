---
date: 2026-12-25
history: Terrain notes that triplanar sides hide their repeats
pages: Engine-Systems/Terrain
by: Claude
---
- **Rock on cliffs and road cuts no longer repeats in a grid** (`render` `terrain.wgsl` `sample_layer`, `taps`): a Triplanar layer's two side projections read its maps as they were, with none of the hex anti-tiling the top gets, so the Rock layer on every steep slope showed the same stones up and along it (Paul, a road cut's walls). The sides now get it too, moved but never turned so strata stay level; the three projections are one loop over one `taps`, and a projection facing under 1% of the way is skipped. Jointless built-in material files (plaster finishes, carpets, sheet floors, gravel, brushed metals, roadside hardware; `editor` `app/built_in_materials.rs` `JOINTLESS`) now shuffle their maps as well as getting patches. Each layer with anti-tiling also draws a 2.3-times larger copy of its maps in noise patches, so a photo's striking feature doesn't come back once a copy at 15 to 20 m. `docs/terrain.md`, `docs/rendering/pipeline.md`.
