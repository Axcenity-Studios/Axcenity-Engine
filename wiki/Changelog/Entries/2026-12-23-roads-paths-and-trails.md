---
date: 2026-12-23
history: Splines and procedural, Known limitations: TerrainPath lays its road; Draw Road tool
pages: Engine-Systems/Splines-and-Procedural, Roadmap/Known-Limitations
by: Claude
---
- **Roads, paths and trails** (`procedural` `roads.rs` `make_road`, `paths.rs` `road_line`, `PathPreset`; `editor` `app/roads.rs`, `viewport/road.rs`; `script` `spline.rs`): a TerrainPath now lays its own road (asphalt or concrete, dashed or solid centre lines, lane and edge lines, curbs with gutters, sidewalks) as a generator, follows the ground beside it, and a trail's `Dip` wears its middle into the ground. Five presets (Road, Street, Concrete Path, Footpath, Trail) set it up in one click in Properties, and World > Terrain > Road draws one with turns snapped like the Angular tool, as one undo step. A SplineFollower's `LaneOffset` keeps cars in their lane. The asphalt is Poly Haven CC0 photography. **Decision:** the road is part of TerrainPath, not a second road system, and asphalt is a project material file rather than a new built-in Material. `docs/architecture/splines.md`.
