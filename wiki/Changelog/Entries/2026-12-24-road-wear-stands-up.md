---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **A road's wear stands up off it** (`procedural` `roads.rs` `add_wear`, `wear_decals.rs` `PlacedWear::road_parts`, `WearDecal::mesh_size`; `editor` `app/roads.rs` `install_used_road_wear`; Paul 2026-12-24 06:09Z road list, section 3): a worn road's patches and tar-sealed cracks now bring their raised meshes, and its leaves against the curb their bank of silt and the curb's damp foot, as Insert has since PRs 1377, 1392 and 1423. The pieces are placed without reading any file (each kind's mesh box is the same for every look), and the editor writes a look's mesh with its pictures, again for a look written before it had one. The leaf litter on a curb's bank still comes only with Insert. `docs/rendering/decals.md`, `docs/architecture/splines.md`.
