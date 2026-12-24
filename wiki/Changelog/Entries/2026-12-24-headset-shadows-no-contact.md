---
date: 2026-12-24
history: Rendering: a VR headset draws no contact shadows and keeps its sharpest shadow map near the eyes
pages: Engine-Systems/Rendering
by: Claude
---
- **Clean hand and character shadows in a VR headset** (`render-types` `GraphicsSettings::for_headset`, `GraphicsSettings::headset`, `EffectiveGraphics::headset`; `render` `HEADSET_CASCADE_SPLIT_BLEND`, `cascade_ends`; Paul's Quest check 2026-12-24: hand shadows "weird" with "a strange silhouette", character shadows weird): contact shadows are off in a headset, where each eye traced its own in steps only TAA smooths (teeth along shadow edges, pale boxes beside the feet, a second outline under a hand), and the nearest shadow cascade ends about 5 units out at about a third of the texel size, so a hand's shadow keeps its fingers. Windows are unchanged. The `character` sample's pinch balls are gone (Paul: in the way) and its ragdoll Dummy stands near the start. Tests `a_headset_draws_no_contact_shadows_and_says_its_a_headset_but_never_saves_that`, `in_a_headset_the_nearest_cascade_ends_where_the_hands_floor_is_and_its_texels_are_fine`. `docs/rendering/shadows.md`.
