---
date: 2026-12-30
---
- **Level crossings stand their signals and gates** (procedural `rail_crossings::Signal`, `LevelCrossings::signals`, `roads::level_crossing_pieces`, street kit `railroad::crossing_signal_reaching`): a road across a track at a level crossing now stands a flashing-light signal with its crossbuck, bell and gate for the lanes coming in each way, on their right, 4 m back from the nearest rail, its arm sized to reach just short of the road's middle. In a game, as a train comes (25 s off, or on the road) the lamps flash in turn and 4 s later the gates come down over 10 s, rising again once it has gone (`crossing_gates`: the arms and lit lamps are MeshParts of their own, run from `Generators::run_trains` with `Trains::whereabouts`).
