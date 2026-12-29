---
date: 2026-12-29
---
- **Faces follow what a line says** (`anim` `line_mood.rs`, `speech::AUTO_MOOD`, `assets` `LipSync::moods`, `face_world` mood layer): the mood `Auto` reads a line's mood from its words phrase by phrase and eases the face between expressions; Character Studio uses it when no expression is picked, and a picked expression now gives the stress accents its mood. `docs/rendering/animation.md`, `docs/editor/character-studio.md`.
