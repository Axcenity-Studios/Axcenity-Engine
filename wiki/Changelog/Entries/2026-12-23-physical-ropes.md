---
date: 2026-12-23
history: Physics: the Rope class (simulated ropes and cords)
pages: Engine-Systems/Physics
by: Claude
---
- **Ropes and cords that hang, swing, carry loads and blow in the wind** (new class Rope; new `physics` `ropes.rs` (first use of the vendored rapier soft-body solver: two-way attached or pinned ends, tension-only tethers, a contact filter for the ends' own parts, per-particle wind), `core` `rope.rs` (`rest_points` catenary, `SoftShape`), `World::soft_shape`/`set_soft_shape`; `scene` `ropes.rs` tube mesh redrawn in place; editor constraint tool draws Rope between two clicks with 15% slack). Not replicated: each device simulates its own. A 64-point rope adds 0.07–0.13 ms a step on the cloud container (tethers to every fourth particle halved it). [Physics](../../Engine-Systems/Physics.md)
