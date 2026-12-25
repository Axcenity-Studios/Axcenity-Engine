---
date: 2026-12-25
---
- **Speech moves the brows and head** (`anim` `face_world.rs` `Spoken`): a line's cues now drive the face's life (talking inside a phrase, glances at a phrase's start, blinks at its end and after some stressed words) and its `SpeechAccent` fills the Procedural layer's `Accent` (brows and head by mood, scaled by `SpeechExpressiveness` and the line's weight). Stacked on the character-life work (PR 1530). `docs/rendering/animation.md`.
