---
date: 2026-12-29
---
- **Character Studio keeps the voice's lines** (editor `character_workspace/speech.rs` `Speech::lines`, `Intent::PlayLine`): the last eight lines the voice made stay while the character is open, listed under Speak a line; one picked plays again in its own expression without the voice, and is what Save line writes. `docs/editor/character-studio.md`.
