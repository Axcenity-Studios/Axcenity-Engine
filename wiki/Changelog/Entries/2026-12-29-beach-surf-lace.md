---
date: 2026-12-29
history: Rendering page notes shore foam as a moving swash line and lace, not a solid band
pages: Engine-Systems/Rendering
by: Claude
---
- **Beach surf as a thin moving swash line and see-through lace** (`render` `water.wgsl` `water_shore_surf`, `SURF_PERIOD`): where water meets a beach or a pile, the foam is now a torn line that runs up and draws back every 9 s, out of step along the shore, kept at least a pixel wide far off, with patches of thin lace behind it and thinning out to sea, never over 80% white. It was one nearly solid white band with hard-edged holes. `docs/rendering/water.md`.
