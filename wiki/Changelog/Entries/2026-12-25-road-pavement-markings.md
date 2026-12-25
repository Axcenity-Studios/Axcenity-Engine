---
date: 2026-12-25
history: Rendering: pavement arrows and words as wear decals
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Pavement markings** (procedural `wear_decals/symbols.rs`, a fifth wear decal group): sixteen kinds of worn white paint at US marking-manual sizes, lane arrows (through, turns, through with a turn, left or right, U-turn, lane ends), ONLY, STOP and SCHOOL in 2.44 m letters, RXR, shared-lane bicycle, yield teeth and lane diamond; flat paint in four ages (fresh by default; a road's markings age with its Wear), worn most where the wheels run. `wear_decals::lane_arrow` lays one at a point pointing the way traffic goes, and `arrow_with_only` an arrow with ONLY before it, for the intersections tool. `docs/rendering/decals.md`.
