---
date: 2026-12-29
---
- **Transit: what the first train walk showed** (`procedural/src/transit/route.rs`, `editor/src/app/transit_steps.rs`, `viewport.rs`): a turn-back line's crossover now starts past the platform's end and is done before the next station's platforms (it began 10 m from the platform's middle, so the drawn route wove between two near stations). Play to watch it run starts the camera on the first station's platform, looking along the way the train leaves. A line's trains' and stations' lamps show no light icons over them unless that train or station is selected.
