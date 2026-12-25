---
date: 2026-12-25
history: Terrain notes that triplanar sides hide their repeats
pages: Engine-Systems/Terrain
by: Claude
---
- **Rock on cliffs and road cuts no longer repeats in a grid** (`render` `terrain.wgsl` `sample_layer`, `taps`): a Triplanar layer's two side projections read its maps as they were, with none of the hex anti-tiling the top gets, so the Rock layer on every steep slope showed the same stones up and along it (Paul, a road cut's walls). The sides now get it too, moved but never turned so strata stay level; the three projections are one loop over one `taps`, and a projection facing under 1% of the way is skipped. Jointless built-in material files (plaster finishes, carpets, sheet floors, gravel, brushed metals, roadside hardware; `editor` `app/built_in_materials.rs` `JOINTLESS`) now shuffle their maps as well as getting patches. `docs/terrain.md`, `docs/rendering/pipeline.md`.
- **Ground photos don't repeat a striking feature** (`assets/terrain/textures/bake.py` `BREAK_UP`, `MARKS`, `PATCHES`): Rock's dark crack cluster, Snow's tracks, Dirt's clay lump and the broad patches of Mud, Swamp Mud, Gravel and Sand came back once a copy, however the anti-tiling moved them. Each is evened out in all its maps (colour, normal, height, occlusion), so it doesn't come back in a low sun and costs nothing at run time; projects' unchanged old copies are replaced on open (`editor` `OLD_GROUND_MAPS`).
