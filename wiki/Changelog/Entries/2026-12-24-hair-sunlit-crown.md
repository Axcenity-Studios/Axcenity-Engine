---
date: 2026-12-24
by: Claude
---
- **A short hairstyle's sunlit crown is lit lock by lock, not as a glossy cap** (`render` `hair.wgsl` `HAIR_UNDER_GLOSS`, `HAIR_UNDER_SUN`, `HAIR_LOCK_SUN`, `LOCK_TIP_FADE`, `LOCK_ROUGHER`, `strand_seen_width`; `HAIR_SHELL_FULL` 0.1 to 0.3): the mesh under the locks keeps less of the highlight and the sun, the locks a little more, a lock fades out toward its tip and is a little rougher than a strand (so its highlight doesn't peak in small dots), the sun fades over a wider band past the head's terminator, and a lock seen edge on at the outline is drawn narrower, so it no longer stands out past it (`vs_motion` reads the normal for this). On the PC at Paul's size the crown's edge went from 9 to 32 px wide and the outline's pale arch from 15 to 7 pixels, at the same cost. `docs/rendering/hair.md` "Strands".
