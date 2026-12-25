---
date: 2026-12-25
history: Footsteps step only while a character is going somewhere (Audio)
pages: Engine-Systems/Audio
by: Claude
---
- **Footsteps only when a character really moves** (`sim` `footsteps.rs` `Walker::pace`): Paul heard steps at random, not when he moved. The walk before a stop counted toward the next stride, and time standing counted as posed feet not lifting, so a step was made up the frame a character set off again (0.45 s before its first foot came down) and on short nudges that never lifted a foot. Now pace is the body's distance from its place eased over 0.1 s (`PACE_TIME`), which ignores jostling on the spot; a character must be at pace and still moving that frame to step, and strides and `FEET_STILL` count only while it moves. Tests: standing, turning and nudging the default character make no steps; setting off again steps when a foot lands; a slow walk steps evenly; a body shaking on the spot is silent. `docs/scripting/api-sound.md` (Footsteps).
