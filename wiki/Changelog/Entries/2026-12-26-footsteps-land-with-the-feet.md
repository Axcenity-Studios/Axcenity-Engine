---
date: 2026-12-26
---
- **Footsteps land with the feet** (`sim` `footsteps.rs`): a posed foot lands where it stops coming down near its lowest, not once back within a fixed height of it. At the default character's new walking pace (Natural preset, 5 units a second) the old band was met 0.15 to 0.2 s before the foot touched the ground, and 0.07 s at a run; now steps are within a frame at a walk and a sprint. The footstep tests read the new pace (a walk step every 0.63 s, a run's every 0.43 s). `docs/scripting/api-sound.md`.
