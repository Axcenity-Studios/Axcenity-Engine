---
date: 2026-12-30
history: Water's reflections of the screen fade into the sky's instead of breaking off in hard-edged patches
pages: Engine-Systems/Rendering
by: Claude
---
- **Water's screen-space reflections fade instead of switching** (`render/src/water.wgsl` `screen_reflection` and the water fragment shader). A ray that came out behind what it crossed used to give the sky at once, so on waves a bank's or a reed's reflection broke into hard-edged patches beside the sky's; it now fades out over a second thickness. Where waves are only a few pixels across, the ray follows a calmer normal (`REFLECTION_CALM_*`, up to 95% of the way to straight up), so what it finds comes in whole bands, and a ray that finds something looks up and down from itself (half and all of `REFLECTION_SOFT`, 0.06 to 0.15 radians; four extra copy reads, only where it found something) and is as sure as those looks keep finding something no farther off than they are off the ray, so a bank's reflection fades out toward the sky. The screen-edge fade is wider (15% of each side). `docs/rendering/water.md`.
