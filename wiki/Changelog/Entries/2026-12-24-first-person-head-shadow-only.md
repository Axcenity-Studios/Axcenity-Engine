---
date: 2026-12-24
history: Characters: the first-person camera no longer sees the player's own head; the head is drawn only into shadows
pages: Engine-Systems/Characters
by: Claude
---
- **First person draws the player's own head only into shadows** (`scene` `own_head.rs`, `TerrainCache::set_headless`; `character` `Controllers::at_its_eyes`; `render` `DrawList::shadow_only`, `Skin::with_joints_squashed`): at the eyes the camera is inside the head, and looking up Paul saw the inside of the forehead and the hair (2026-12-24, Overgrown Street). The character's items are now drawn only into shadows, and the camera sees a copy of each skinned item that reaches past the head with the head joints squashed to the head bone's base; hair, brows, lashes, eyes, teeth and hats get no copy. Shadows, ray-traced reflections, other players and the server keep the whole head. **Decision:** squash joints in a camera-only copy (as engines hide a bone for the owner) rather than cut triangles or clip in the shader: no mesh is rebuilt, no shader changes, and strands follow their anchor's joints. `docs/scripting/api-character.md`.
