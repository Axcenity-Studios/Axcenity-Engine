---
date: 2026-12-25
history: A playing face take holds the parts of the face it moves (face capture C3b)
pages: Architecture/System-Inventory
by: Claude
---
- **Face takes hold the face** (`core`, `anim`): a clip that keys a FaceControls' controls is a performance of their parts (lids, gaze, brows, mouth, and the head when it also keys the head or neck bone). `Animators` sets `FaceState::captured` from the clips playing; the face's blinks, glances, brow drift, head follow and the lip sync's mouth, brows and nods step aside for the held parts and ease back over 0.3 s; the lip sync keeps time underneath. **Decision:** the hold is read from what the clip keys rather than set by a script, so any face clip, captured or keyed by hand, wins over the face's own motion; no script method until a live feed (C4) needs one. `docs/rendering/animation.md`.
