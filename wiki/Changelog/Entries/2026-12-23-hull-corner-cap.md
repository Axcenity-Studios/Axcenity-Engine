---
date: 2026-12-23
history: Hull corner cap: Physics' performance table and an Optimization Log entry
pages: Engine-Systems/Physics, Performance/Optimization-Log
by: Claude
---
- **A model's collision hull keeps at most 128 corners** (`physics` `shapes::HULL_CORNERS`, `fewer_corners`; cinematic assets, found by the CA1b PC run; `docs/architecture/physics.md`): a scanned rock's hull of 1,842 corners made the weather's sky-visibility rays, cast every 8th frame in clear weather, take about 55 ms against 16 rocks (21–27 ms on the PC, counted under Animation). Past 128, the hull keeps the corner farthest out along each of 128 directions round a ball; it lies inside the whole hull. Now 5 ms.
