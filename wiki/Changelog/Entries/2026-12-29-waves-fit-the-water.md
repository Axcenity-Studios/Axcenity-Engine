---
date: 2026-12-29
history: Water: a terrain's ponds, lakes and rivers get waves that fit their size
pages: Engine-Systems/Terrain
by: Claude
---
- **Waves that fit the water** (`core::water::sizes`, scene `TerrainWater::sized`): each body of a Terrain's flood and painted water gets waves for its width, from fine ripples on a pond to the full default on water 400 units wide, and a sloping painted river flows down its length (current and wave direction) with calmer waves. Only wave settings left at their defaults follow; a value set by hand is kept. What floats rides the same waves. Limit: one current per body, so a river that bends back on itself has none.
