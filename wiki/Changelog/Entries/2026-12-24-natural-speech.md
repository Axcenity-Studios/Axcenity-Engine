---
date: 2026-12-24
---
- **Natural speech: typed lines, coarticulated lip sync and speech cues** (`anim` `speech.rs`, `pronounce.rs`, `lip_sync.rs` `LipStyle`; `script` `FaceControls:Say`; editor `character_workspace/speech.rs`): a line of text becomes a lip sync (CMUdict pronunciations, Klatt durations, an explicit-duration alignment to a recording when there is one) carrying its mood and its cues (phrases, questions, stressed words); the Natural lip sync style blends visemes per articulator with a dominance model and closes the lips on MBP and FV. Character Studio's Expressions page gets Speak a line. No voice ships yet (Paul is picking one: the Kokoro mood-steering samples, 2026-12-24). `docs/rendering/animation.md`, `docs/editor/character-studio.md`.
