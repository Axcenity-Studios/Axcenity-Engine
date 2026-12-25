---
date: 2026-12-25
by: Claude
---
- **The sky takes light scattered more than once, and Neutral keeps a blue-sky shade's red** (`render` `atmosphere.rs` `Air::scattered_on`, `tone_mapping.rs` `neutral`, post.wgsl `tone_map_neutral`; `scene` `weather/far.rs` `learn_sky`; Paul's new house, 2026-12-25). Hillaire's multiple scattering table is added to the Atmosphere's sky (the scale it stood in goes from 4 to 2.6), so a sunset's sky away from the sun is no longer red all over. Neutral tone mapping took the same amount off each channel in the darkest colors, which drew shade under a blue sky teal (blue 11 times red); it now takes it off in proportion there (under 5), greys and lit colors unchanged. The far weather field takes the sky's share under its roofs (learned from the near field, guessed at a roof's edge), so a house's shaded walls don't darken past 32 units. Details: `docs/rendering/sky.md`, `docs/rendering/post.md`.
