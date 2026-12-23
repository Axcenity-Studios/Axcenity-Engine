---
date: 2026-12-23
by: Claude
---
- **Window shutters and door hardware from model files** (new `procedural` `floor_plan/shutters.rs` `Fittings`, `DoorFit`; `openings.rs` window blocks and `Leaf::hardware`; `breakable.rs` leaf pieces `Deadbolt`, `Kickplate`; PlanOpening `Shutters`, `ShutterColor`, `HandleModel`, `DeadboltModel`, `KickplateModel`; editor Properties model pickers and a Door hardware section). A window hangs a chosen shutter model each side, painted `ShutterColor` through its `Paint` material; a door's leaves take a handle on each face (the hand whose lever points to the hinges), a deadbolt over it and a kickplate across the foot, swinging with the leaf. Missing files make nothing and keep the built-in lever. `docs/editor/floor-plans.md`.
