---
date: 2026-12-24
history: Contact shadows without TAA reach 0.3 units, so a neck's shadow on a shoulder is no longer a stair of bands
pages: Engine-Systems/Rendering
by: Claude
---
- **Shoulder bands in Character Studio's Face view** (`render` `lighting.wgsl`, `STILL_CONTACT_REACH` 1 to 0.3 units): close up, the neck's shadow on a shoulder showed as a stair of dark bands, each a copy of the neck's outline drawn by one of the contact shadows' still steps (they stand still without TAA, and the studio draws with MSAA). They now search only as far as the gaps the shadow maps miss (about 10 cm on a character), and the shadow maps shade the rest. Same view with and without contact shadows: 2538 shoulder pixels more than 6 levels apart before, 272 after; `soft_shadow_copies` still passes (31 edge turns beside the legs). TAA's path is unchanged. Details: `docs/rendering/shadows.md`.
