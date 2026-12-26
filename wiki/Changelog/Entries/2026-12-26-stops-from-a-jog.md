---
date: 2026-12-26
---
- **Stops from a jog with braking steps** (`anim` `steps.rs` `Brakes` and `StateDef.other_foot`, `animators.rs` distance matching, `gameplay` `humanoid.rs` `JogStop`, `assets/characters/human/jog_stop.py`): let go of at a jog or sprint, the default character brakes on the foot that comes down next and glides over it, takes a second braking step, leans back and sinks, then settles into standing. The stop starts at the braking step that glides as far as the body still goes and plays faster or slower so the planted foot keeps pace with the body (distance matching). Moving again cuts it short. Before, a stop blended from mid-stride to standing in a quarter second. `docs/scripting/api-character.md`.
