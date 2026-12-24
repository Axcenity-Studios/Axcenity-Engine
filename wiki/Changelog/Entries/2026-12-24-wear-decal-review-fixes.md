---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Wear decals after Paul's review** (`procedural` `wear_decals/`; `render` `decal.wgsl`): the open pothole is 8 cm deep (was 11) with a wall that slopes in over a fifth of its width and dark grit round it (light pebbles read as bright specks); the utility trench's concrete is greyed with dirt and wheel grime, half of them with a tar band over the saw cuts; skid marks fade in over half their length and out over the last quarter, narrowing as they fade, and burnout rings are drawn in overlapping laps so a loop has no seam where it crosses itself; curb leaves are heaped thicker, with some big ones, more twigs and strays blown onto the road; litter and vehicle debris colours are weathered. Decal parallax takes 12 steps looking straight in and up to 32 at a low angle, and its shift stops growing below about 12° from the surface (`PARALLAX_LOWEST`), so a hole's far wall isn't sliced into streaks or smeared. `docs/rendering/decals.md`.
