---
date: 2026-12-24
history: Splines and procedural: street trees and benches in a planting strip
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Street trees and benches** (procedural `strip_furniture.rs`, from Paul's review of the sidewalk pictures, where empty tree grates read as manholes): a planting strip's trees are the engine's own (TerrainPath `StreetTree`, presets grown young by `StreetTree::recipe`, StreetTree MeshParts over "TreeTrunks" colliders; the editor's `install_used_street_trees` writes `assets/trees/Street<Species>`), every `TreeGrateSpacing` units, clear of junctions (7.5 m) and street lights (3 m); a paver strip's grates lie only under trees (`tree_grates` takes the planned spots), sit 14 mm down in their frames with a round collar at the trunk over a pit 75 mm deep (Apply keeps the ground under a paved strip well below it), and `StripBenches` sets cast iron park benches (curved slats, scrolled armrests, two end frames, a slim middle strap, a back 950 mm up) between them. `docs/architecture/splines.md`, Sidewalks, planting strips.
