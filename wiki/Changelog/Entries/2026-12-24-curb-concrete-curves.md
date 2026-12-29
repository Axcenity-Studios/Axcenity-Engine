---
date: 2026-12-24
history: Splines and procedural: curbs in formed concrete; swept textures follow their own middle line round bends
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Curb concrete and texture stretch on curves** (Paul's road brief): a road's curbs use the engine's own formed concrete (`streetscape::CURB_MATERIAL`, maps from `assets/roads/textures/curb.py`, written by the editor's `install_used_street_materials`). `mesh_edit`'s sweep measures texture U along the line through the profile's middle instead of along the path, so pieces set off the road's centre (sidewalks, curbs) keep their texture's size round bends: measured on an S-curve and a 14 m radius street curve, sidewalks went from 0.95 to 5.1 m a copy (meant 2.8) to 2.4 to 3.2, and curbs to within 2%. Widths of curbs, strips and sidewalks already held within 2 cm round both. `docs/architecture/splines.md`, `docs/editor/sketches.md`.
