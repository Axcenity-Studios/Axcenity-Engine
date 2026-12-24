---
date: 2026-12-24
---
- **Street kit hydrants and lids** (`procedural` `street_kit/hydrants.rs`, `street_kit/stencil.rs`): FireHydrant, HydrantMarker, ValveLid, CurbPaintFireLane and CurbPaintNoParking join `street_kit::KIT` (group "Hydrants and lids"). Curb words are geometry from a small stroke font (`stencil::letters`), so they need no texture or decal and stay sharp up close. `docs/architecture/splines.md`.
