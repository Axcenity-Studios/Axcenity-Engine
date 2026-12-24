---
date: 2026-12-24
---
- **Rocks and wood, generator 4** (`procedural` `debris/wood.rs`, `debris/bake.rs`, `debris/fungi.rs`; Paul's 2026-12-24 review of the guide pieces). Stumps are taller vertical trunks with flared buttresses, a hollow top (`Tube::hollow`, `wood::face_shape`, baked rot), roots that arch off the soil (`lay_along_ground` arch) and shelf fungi on the shaded side. **Bug:** a vertical trunk's first ring was flat (degenerate frame), spiking a radius under the ground and lifting every stump; fixed and guarded by a test. `docs/editor/debris.md`.
