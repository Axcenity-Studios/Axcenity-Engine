---
date: 2026-12-24
---
- **Rail crossing signal's crossbuck** (`procedural` `street_kit/railroad.rs`): CrossingSignal and CrossingSignalGateDown now carry the road signs' own R15-1 Crossbuck blades (`signs::plates_alone`, printed retroreflective sheeting with aluminium backs) in place of the kit's own blades, as agreed with the signs thread, so a passive crossbuck RoadSign and a flashing-light signal look the same. Street kit parts can now carry a finish of their own (`Part::finished`).
