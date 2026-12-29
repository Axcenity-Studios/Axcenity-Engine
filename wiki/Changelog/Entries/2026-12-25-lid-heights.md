---
date: 2026-12-25
---
- **Upper and lower lid height per character** (`anim` `face_play.rs` `LidPlacement`, `gameplay` `description.rs`, human base `manifests.py` `LIDS`): the body's `UpperLidHeight` (-1 to 1) and `LowerLidHeight` (0 to 1) attributes, set by two new Eyes sliders in Character Studio, are added to `Eye_Closed`/`Eye_Wide` and `Lower_Lid_Raise` after the blink is held to the eye's room, scaled by how open the eye still is, so blinks and closed-eye expressions still close all the way (Paul: "upper and lower eyelid placement"). **Decision:** attributes, not identity shapes: a plain shape moves the lid at rest and leaves the blink short of shut or past it. `docs/rendering/animation.md`.
