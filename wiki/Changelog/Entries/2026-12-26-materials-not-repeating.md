---
date: 2026-12-26
history: Terrain notes that built-in materials, road surfaces and bark are evened at bake time too
pages: Engine-Systems/Terrain
by: Claude
---
- **Built-in materials, road surfaces and bark don't repeat a striking feature** (`scripts/tile_evening.py`, used by `assets/surfaces/bake.py` `EVEN`/`BOARDS`, `assets/roads/textures/bake.py` `EVEN` and `stains`, `ashlar.py`, `curb.py`, `sidewalk.py`, `pavers.py`, `assets/trees/textures/bake.py` `BARK_EVEN`): tiled 8 by 8, Marble's vein clusters, Wood's pale streaks, one pale plank, the cobblestones' dark rows, the bridge concrete's two dark drips, the ashlar's dark blocks and broad patches, the curb's and sidewalk's broad swells, the pavers' diagonal bands and the barks' dark patches (and the smooth bark's curved ridges) came back once a copy. Photos are evened out in all their maps as the ground photos were (the darkest bark cracks keep their colour); the generated sets have fainter broad noise; each plank's and ashlar block's shade is drawn toward the average, keeping the block's warmth and the stone's average colour; the pavers' tint, a random one in each of red, green and blue (some pink, green or blue), now leans only redder or browner. Projects' unchanged old road and bridge maps are replaced on open (`editor` `OLD_ROAD_SURFACE_MAPS`).
