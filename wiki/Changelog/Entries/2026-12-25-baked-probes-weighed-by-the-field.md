---
date: 2026-12-25
by: Claude
---
- **Baked light probes are weighed by the weather field** (`render` lighting.wgsl `probe_agrees`, `field_cell_open`; Paul's Overgrown Street, PC walk into a house). A street's baked volume has probes every few units through its houses, and those standing in the open lit the rooms as the street: the far end of a room read 14.1 with them, 2.4 without and 2.9 with ray traced GI. Each of the eight probes round a surface now counts only as far as the field says it stands as open to the sky as the surface; the rest is doubted and goes to the sky the field lets in. A probe in a wall's cell is judged by the most open cell beside it: the street's brightest probe round HouseFarWest's back wall stood in one, and was trusted until then (player diagnostic `which_probes_light_a_point`). Details: `docs/rendering/sky.md`.
