---
date: 2026-12-30
history: Roads: a boardwalk stands on timber piles from 20 cm over the ground, and Timber piles is a bridge type
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Boardwalks stand on timber piles** (`BridgeKind::Pilings`, `structures/bridges/trestle.rs`, `elevation::Clearance`). A boardwalk raised on Bridge points was filled up to like a road until 3 units (1 m) over the ground, then got a concrete slab, parapets and abutments. It now stands on a timber trestle from 0.6 units (about 20 cm) over the ground (`Clearance::BOARDWALK`, threaded through `elevation::shape`, `shapes`, `spans` and `structures::stretches`, so Apply leaves the ground under it alone): pairs of round 250 mm piles every 2.4 m at most, a doubled 2 by 10 cap beam across each, a rim board down each side and X bracing on bents more than 1.2 m tall, with no slab, parapets or abutments. A boardwalk's Girder bridges (the default) are built this way, and any road can pick Timber piles. **Decision:** the dark deck the boards lie on stands for the stringers rather than modelling joists under it: it already reaches 0.8 units (28 cm) down, as deep as a rim joist and its boards. `docs/architecture/splines.md`, Structures. [Splines and procedural](../../Engine-Systems/Splines-and-Procedural.md)
