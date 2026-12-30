---
date: 2026-12-30
history: Characters and Known limitations say edit mode stands described characters in their starting state, not at rest
pages: Engine-Systems/Characters, Roadmap/Known-Limitations
by: Claude
---
- **Characters stand while you build** (`editor` `app/edit_characters.rs`): the Game Editor's edit mode posed described characters at rest, the A-pose, which reads as broken to a newcomer. It now keeps each Animator's state machine in its copy, so a character stands in the first frame of the state it starts in (Idle), and a Fighter with bare hands in the first frame of its boxing stance; nothing moves and nothing is saved. Clicking and End go by the parts' boxes, and Character Studio and the animation tools pose their own previews, so nothing relied on the rest pose. `docs/editor/character-studio.md`.
