---
date: 2026-12-24
---

- **Level head** (`assets/characters/human/head_level.py`, `HumanoidAnimations.glb`; test `the_idle_and_walk_hold_the_head_about_level`): the library's head rests tipped back against ours, so every take turned the head 9 to 21 degrees down (the Idle about 13) and characters looked tired, their eyes under their lids (Paul, 2026-12-24). Every Head key is raised 11 degrees from rest: the Idle is level to 4 degrees down and keeps its movement. In the standing idles the head's constant lean to one side and turn (the Idle 2.9 and 2.6 degrees) are taken out too.
- **Face view** (editor `character_workspace/stage.rs` `ViewPreset::Face`, `CharacterWorkspace::focus`, `eyes`): straight on at the eyes' height as posed (was 12 degrees round and a little above, at the head bone a tenth of a unit below the eyes). With the Studio's front light, its reflection now shows in the upper iris. Details: `docs/editor/character-studio.md`, `assets/characters/human/README.md`.
