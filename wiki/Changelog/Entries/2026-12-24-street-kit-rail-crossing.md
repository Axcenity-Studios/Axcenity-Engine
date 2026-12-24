---
date: 2026-12-24
---
- **Street kit railroad crossing** (`procedural` `street_kit/railroad.rs`): RailCrossing, CrossingSignal, CrossingSignalGateDown and RelayBungalow join `street_kit::KIT` (group "Railroad crossing"). The gate's two states are two pieces, as the kit's pieces don't move. Decision (with the signs thread): the mast's crossbuck blades take the signs' Crossbuck face once PR 1435 is on main, so passive and flashing crossings look the same; until then they are the kit's own geometry. The stroke font gains D. `docs/architecture/splines.md`.
