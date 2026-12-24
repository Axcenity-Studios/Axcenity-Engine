---
date: 2026-12-24
history: Splines and procedural: asphalt's pale stones toned down up close
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Softer asphalt stones** (`assets/roads/textures/bake.py`; editor `app/roads.rs`; from the PC stills of the grittier asphalt): in a low sun the pale stones read as salt-and-pepper speckle in the near field, so each pixel brighter than its surroundings is drawn a fifth nearer them, and the stones' glint in the roughness is cut by the same. Further away it still reads as an even grit. Projects with the first Asphalt 015 maps, unchanged, are brought up to date like the older ones (`OLD_ASPHALT_MAPS` now lists each old version). `docs/architecture/splines.md`, Looks.
