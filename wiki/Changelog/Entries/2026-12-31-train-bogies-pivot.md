---
date: 2026-12-31
---
- **Train bogies pivot** (`procedural/src/rail/train.rs`, `rail/stock/bogies.rs`): each car's two bogies are MeshParts of their own, posed on the track under them and turned to the line between their wheelsets (`bogie_at`), so on a 25 m curve every wheel stays on a rail's head where the bogies baked into the body cut across the rails.
