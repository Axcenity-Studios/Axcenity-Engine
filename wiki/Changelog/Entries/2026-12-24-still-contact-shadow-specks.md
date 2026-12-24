---
date: 2026-12-24
history: Contact shadows without TAA no longer leave a row of dark specks along a leg's shadow beside it
pages: Engine-Systems/Rendering
by: Claude
---
- **Contact shadow specks without TAA** (`render` `lighting.wgsl`, `contact_blocked`): after the sawtooth fix, Character Studio still showed a short row of dark specks along the top of a leg's shadow right beside it. With the steps standing still, a step passing beyond the blocker's assumed thickness was a hard cut that changed from pixel to pixel. A step is now blocked by degrees: weighed between the four prepass texels round it, ramped in past the bias and faded out over the last 40% of the thickness. Edge turns beside the legs in `soft_shadow_copies` go from 52 to 35 (33 with contact shadows off); TAA's path is unchanged. Details: `docs/rendering/shadows.md`.
