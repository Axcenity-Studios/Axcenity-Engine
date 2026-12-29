---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Decals get wet like the surface under them** (`render` `decal.wgsl`; Paul's PC stills of PR 1423, 2026-12-24): a projected decal now takes the weather as a surface that pools does: a film, water gathered in the world's broad low spots and in its own height map's cracks and holes (so a pothole's floor fills with rain), and the same puddles, all from the world-space noise the surface under it reads. Until now it had a film only, so a patch stayed matte and drier-looking than the soaked road round it. `docs/rendering/decals.md`.
