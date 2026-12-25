---
date: 2026-12-25
---
- **Voice hand test and a voice that matches the body** (editor `app/guide_steps/voices.rs`, `voices.rs` `first_voice`): the voice picker's hand test now scrolls back to Speak a line, waits in real time for each line, and fails on a line not said; on the Fedora PC it passed with five voices (Qwen3 18–22 s for the first line with the model load, 7–9 s a new take; ZONOS3 2–3 s). A model picked in Character Studio starts on a man's or a woman's voice to match the body type. `docs/editor/character-studio.md`.
