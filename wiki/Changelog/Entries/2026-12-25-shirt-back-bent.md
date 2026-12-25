---
date: 2026-12-25
history: Physics: the default shirt's back is pulled taut, its folds flattened, as the chest bends forward, so no diagonal crease in a landing
pages: Engine-Systems/Physics
by: Claude
---
- **A bent back pulls the shirt taut** (`anim` `correctives.rs`, `garment_cloth.rs`; `assets/characters/human/back_bent.py`). In a landing the default shirt's modelled folds stayed on its stretched back, and one showed as a diagonal crease from the right shoulder blade toward the spine (Paul, 2026-12-25). Neither the shoulder nor the arm made it. The shirt now has a corrective shape of its own, `Corrective_Back_Bent`: its back as skinning poses it with the chest bent 30° on each of its two bones, folds smoothed away and normals with them, carried back to rest. A garment leans on shapes of its own by its own bones (`GARMENT_CORRECTIVES`, `correctives::drive_own`), from 12° of the upper chest's forward bend to 30°, so walking, jogging and sprinting don't use it and a crouch, landing, roll or slide does fully. The cloth's ties to the skin move with the shape before they pull the cloth taut, and read the stretch without it. The back's drawn normals turn about a fifth less from their neighbours' in the landing (`a_bent_back_pulls_the_shirts_folds_flat`). `docs/rendering/animation.md`. [Physics](../../Engine-Systems/Physics.md)
