---
date: 2026-12-30
---
- **Hedges stand on the real ground under trees and roofs** (`procedural` `surface.rs`, `hedges.rs`): `Surfaces` passes through a model's leaves (`ModelMaterial::is_leaf`), and a hedge reads its ground with `Surfaces::below_within` from only its height over the curve (4 units at the least), so a maple's crown or branches, or a porch roof, over a hedge no longer lift its pieces into them (they showed as a tall leafy slab and as loose leaves beside the trunk). SplineScatter no longer stands things on leaves either. `docs/editor/hedges.md`.
