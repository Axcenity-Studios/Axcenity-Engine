---
date: 2026-12-23
history: Physics: custom mesh ropes (Rope LinkMesh)
pages: Engine-Systems/Physics
by: Claude
---
- **Custom mesh ropes: chains and cables from your own model** (Rope `LinkMesh`, `LinkStyle` Links/Bend, `LinkLength`, `LinkTwist`; new `scene` `rope_links.rs`: `Path` with parallel-transport frames by arc length, `Fit` (longest axis along the rope, as wide as `Thickness`, whole number of copies), stiff links as shared model pieces, bent copies as one in-place mesh per piece; `ModelPiece::item`; editor `Edit::PickLinkMesh` imports a model outside the project; `LinkMesh` in `project::validate::refs`, `scene::preload`, `PreloadAsync`). Draw-only: physics unchanged. [Physics](../../Engine-Systems/Physics.md)
