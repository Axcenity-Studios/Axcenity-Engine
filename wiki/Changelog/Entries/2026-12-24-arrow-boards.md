---
date: 2026-12-24
history: Arrow boards and roll-up signs: a trailer arrow board with flashing and sequential patterns, and roll-up signs on spring stands
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **WorkZoneDevice** gains `ArrowBoard` and `RollUpSign` (`procedural/src/signals/work_zone.rs`). An arrow board is a Type C 96 × 48 in panel of 35 hooded amber lamps, its bottom 7 ft up on a mast over a two-wheel trailer (axle, fenders, levelling jacks, tongue jack, battery box under a solar panel). `ArrowMode` (`Enum.WorkZoneArrowMode`) picks FlashingArrow, SequentialArrow, SequentialChevron, DoubleArrow or Caution, pointing toward `PassSide`. Each group of lamps is one MeshPart, `ArrowLamps`, switched between its own lit and dark models by `Generators::run_signals` (`work_zone::Pattern`, a 1.6 s cycle, 37.5 a minute), so every board shows the same step. A roll-up sign is any `Sign` face (RoadWorkAhead by default) in fabric on crossed ribs, a foot up on a twin-spring stand with four legs. Details: `docs/editor/traffic-control.md`.
