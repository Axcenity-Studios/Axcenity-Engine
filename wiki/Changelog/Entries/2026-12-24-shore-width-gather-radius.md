---
date: 2026-12-24
history: Terrain notes ScatterRule ShoreWidth and GatherRadius
pages: Engine-Systems/Terrain
by: Claude
---
- **Scatter rules that gather round the water's edge or round other plants** (Paul's notes on the round 3 biome comparison, 2026-12-24). New ScatterRule properties: `ShoreWidth` keeps a rule within that many units of a water's edge, either side (the nearest sample of the other wetness, found ring by ring; chunk keys take in their neighbours' water that far out), and `GatherRadius` keeps it within that many units of what earlier rules placed. The Swamp's cattails, sedges, duckweed and fallen wood now crowd the banks, its pools are wider and run into each other, and its mud is lighter and wetter; the dunes get tiny pebbles and twig bits round each tuft; the taiga's needle carpet is thicker, its moss drifts' edges ragged and browned into the floor, with more saplings and a few logs. `docs/terrain.md`.
