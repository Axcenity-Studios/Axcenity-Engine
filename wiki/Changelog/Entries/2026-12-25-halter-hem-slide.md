---
date: 2026-12-25
history: Characters: the halter turtleneck's back hem stays down on a muscular build, so no strip of the back is open under it
pages: Engine-Systems/Characters
by: Claude
---
- **The halter turtleneck's back hem no longer rides up on a muscular build** (`assets/characters/human/hem_slide.py`). On the fit gate's muscular man a strip of the lower back, 1 to 2 cm tall, was open under the halter's back hem at rest and in the stride: skin its cover map hides with no cloth over it (hidden skin 22.21 mm at rest, 27.74 mm in the stride). The halter's own copy of the muscular build, from MakeHuman's clothes file, lifts the hem 14 mm where the skin under it goes 13 mm down. `hem_slide.py` (plain Python, run after `wardrobe.py` and `wardrobe_shapes.py`) splits each of the halter's single build shapes (muscular and heavy, both frames) into its part over the skin and its part out from it, below the armholes: the part over the skin becomes the skin's own, the rise off it stays the garment's. The strip is gone; hidden skin is 1.42 mm at rest and 4.02 mm in the stride, and no other fit-gate reading moved. The shapes that mix two builds keep MakeHuman's, since no fit-gate body uses them. `docs/editor/character-studio.md`. [Characters](../../Engine-Systems/Characters.md)
