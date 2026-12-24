---
date: 2026-12-24
by: Claude
---
- **Floor plans: rectangular downspouts with a 45° kick onto a trough splash block** (Paul's 2026-12-24 notes and reference photo; `procedural` `floor_plan/roof_edges.rs` `downspout`, `spout_profile`, `splash_block`). A downspout is now a rectangular 2 by 3 inch pipe (0.22 by 0.145), its corners a little round, bent round smoothly (`Joins::Round` 0.25), 0.09 off the wall (was round, 0.14 off). Its foot kicks out 0.35 and down at 45° (it was a level elbow 0.9 long), with the mouth's lowest edge 0.2 over the splash block's channel. The splash block is a swept trough (`SplashBlock`: a channel between raised sides, open at the far end) closed against the wall by a `SplashBlockEnd`, centred on the pipe's line and tilted with the ground. `docs/editor/floor-plans.md`.
