---
date: 2026-12-30
history: Roads: roadside reflectors face the traffic and shine back at headlights
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Roadside reflectors shine back at headlights** (`procedural` `road_props/jersey.rs` `reflector`, `road_props::reflective`). A concrete barrier's top reflector faced across the road, edge-on to the headlights coming along it, so it never lit up. Its plate now stands square to the road and its lens faces the traffic coming on in the lane beside it (both ways on a median). The lenses, delineator and cable barrier bands, crash cushion noses and the yellow of guardrail end markers have `retroreflection` 1, as sign sheeting does. Behaviour: `docs/architecture/splines.md`, Barrier. [Splines and procedural](../../Engine-Systems/Splines-and-Procedural.md)
