---
date: 2026-12-24
history: Character Studio's Studio stage has a soft front light, so faces and eyes aren't lost under the high sun
pages: Engine-Systems/Rendering
by: Claude
---
- **Studio stage front light** (editor `character_workspace/stage.rs` `front_light`, `stage_lights`; `player` `character_capture.rs` light `studio-front`): the Studio stage's sun stands high, so both eyes sat in the brows' shadow and the iris and pupil read as one dark disc (the faces work, 2026-12-24). Studio and the face preview's Neutral now add a portrait key light ahead of the face (a softbox 2.5 units square, 5.5 units off, 15° up, 30° round away from the sun, brightness 2.4) and keep half the sun (cloud render of the Face camera with the lighter irises: face mean 72 to 121 of 255, eye band 60 to 103, contrast 23 to 25, so the face keeps its shape). A first, weaker version (1.2 at 9 units, the exposure trimmed to 0.88) only softened the shade. The capture tool's `studio-front` is the same; `studio` stays as it was, so older sets compare. Found on the way: Lighting's `Ambient`, which the stages set, isn't read by the renderer. Details: `docs/editor/character-studio.md`.
