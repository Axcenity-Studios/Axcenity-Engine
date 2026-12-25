---
date: 2026-12-25
history: Splines and procedural: reflectors and weathering on bike lane separators
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Bike lane separator polish** (Paul's review of the separators): flex posts' bands are reflective sheeting (`retroreflection` 1) and the posts wear a domed cap (`road_props::flexible_post_cap`, "BikeSeparatorCaps"); armadillos' inserts are yellow, reflective and cover most of both sloped ends; curb blocks have a 160 x 70 mm yellow reflector on the end traffic reaches first ("CurbBlockReflectors"), 30 mm chamfers, and the roadside kit's precast concrete (`PRECAST_CONCRETE_MATERIAL`) with coordinates that put its road grime along each block's foot. `docs/architecture/splines.md`, Bike lanes. Worn road paint is matte (`road_paint.py` roughness from 0.72, was 0.55: a green lane glared near white into a low sun); the editor's `refresh_old_road_maps` (was `refresh_old_asphalt`) replaces an unchanged old paint map (`OLD_ROAD_PAINT_MAPS`).
