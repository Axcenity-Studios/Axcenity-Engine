---
date: 2026-12-24
history: Character Studio's Studio stage has a soft front light, so faces and eyes aren't lost under the high sun
pages: Engine-Systems/Rendering
by: Claude
---
- **Studio stage front light** (editor `character_workspace/stage.rs` `front_light`, `stage_lights`; `player` `character_capture.rs` light `studio-front`): the Studio stage's sun stands high, so both eyes sat in the brows' shadow and the iris and pupil read as one dark disc (the faces work, 2026-12-24). Studio and the face preview's Neutral now add a softbox ahead of the face (2.5 units square, 9 units off, 25° up, 30° round away from the sun, brightness 1.2) and trim the exposure to 0.88, so the shade is lifted and the skin is about as bright (cloud render of the Face camera: face mean 82 to 88 of 255, eyes 55 to 61, contrast 30 to 25). The capture tool's `studio-front` is the same; `studio` stays as it was, so older sets compare. Found on the way: Lighting's `Ambient`, which the stages set, isn't read by the renderer. Details: `docs/editor/character-studio.md`.
