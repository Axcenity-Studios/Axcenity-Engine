---
date: 2026-12-29
---
- **A ferry sails between two slips** (`procedural` `ferry/run.rs`, `ferry/placed.rs`, `ferry/hull.rs`; `core` Ferry `Destination`, `Speed`, `StopTime`, `StartDelay`, `Departed`; `script` frame calls `Generators::run_ferries`): a Ferry with a Destination slip sails there and back for good on the shared clock, out along one ramp's line and in along the other's, never turning round, its ramps (parts of their own) coming down at each slip. A character on it is carried by its controller; loose parts on its car deck (a parked car) are moved with it each frame. **Decision:** a Destination on the Ferry, not a TransitLine stop, for now; a ferry line can list slips later. `docs/editor/ferries.md`.
