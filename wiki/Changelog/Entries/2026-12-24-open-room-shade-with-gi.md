---
date: 2026-12-24
by: Claude
---
- **A small open room's shade isn't black with ray traced GI** (`lighting.wgsl` `ProbeLight::doubted`, `sky_open`; Paul 2026-12-23). In a floor plan room with no roof, walls thinner than the finest probe grid's spacing left too few probes seeing a shaded spot, and the cut-off that keeps a closed hallway's far end dark (`PROBES_SEEN_TRUSTED`) turned its light off: the shaded wall drew nearly black, under a wavy line, with bright corner spots. The share given up now goes to the sky as far as the weather field's roofs say the spot is open, so a closed room stays dark. **Decision:** use the roofs the sky occlusion already reads rather than DDGI's view bias or a lower cut-off, which both lit the closed hallway again (9 to 33 and 45 of 255). Test `a_small_open_rooms_shade_isnt_black_with_ray_traced_gi`: the shade's mean from 92 to 227, against 232 with GI off. Details: `docs/rendering/ray-tracing.md`.
