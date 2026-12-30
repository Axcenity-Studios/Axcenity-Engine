---
date: 2026-12-30
history: Water's reflections of the screen fade into the sky's instead of breaking off in hard-edged patches
pages: Engine-Systems/Rendering
by: Claude
---
- **Water's screen-space reflections fade instead of switching** (`render/src/water.wgsl` `screen_reflection` and the water fragment shader). A ray that came out behind what it crossed used to give the sky at once, so on waves a bank's or a reed's reflection broke into hard-edged patches beside the sky's; it now fades out over a second thickness, and a ray that finds something looks up and down from itself in three steps of up to `REFLECTION_SOFT` radians (0.06 to 0.15, by how fast the normal turns and by roughness) and is as sure of its find as those looks keep finding something, so a bank's reflection fades out toward the sky. The screen-edge fade is wider (15% of each side). `docs/rendering/water.md`.
