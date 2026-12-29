---
date: 2026-12-25
---
- **The sun's bounce lights the shade under crowns** (`render` lighting.wgsl `canopy_bounce`, `exposure_canopy`; `scene` weather `roof_cells`): with no light probe over a point and the weather field's canopy over 0, `surroundings` adds the sun on the open ground × `1 − canopy` × needle-litter albedo (mostly from below and the side) plus light through the leaves, as open to the sky as the field says (none in rooms), through the clouds, none at night. The field packs crowns in clear weather too. `AXCENITY_NO_CANOPY_BOUNCE=1` / `AXCENITY_CANOPY_BOUNCE`. Test `renderer/tests/canopy_bounce.rs`. `docs/rendering/sky.md`.
