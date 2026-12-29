---
date: 2026-12-28
by: Claude
---

- **Reflections under a roof see only the sky their lobe sees** (`lighting.wgsl` `sky_cone_share`, `cones_overlap`, `probes_bent`): with light probes, a rough reflection's share of the sky is held to the overlap of the open sky's cone (round the probes' first band, as wide as the sky's share of the surface's light) and the reflection lobe's cone (Jimenez et al. 2016). A floor of roughness 0.6 under a roof reflected 0.38 of the sky where its lobe sees about 0.18; the probes' first band can't hold anything narrower than a hemisphere. It only ever takes light away. `light_probes_shade_the_sky_a_roof_hides_in_reflections` failed on main since probe visibility (938eccd08), which had removed a probe under the floor that had darkened it by chance.
