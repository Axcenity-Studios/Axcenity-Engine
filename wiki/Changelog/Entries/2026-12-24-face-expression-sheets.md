---
date: 2026-12-24
history: The tongue is now the human base's only face part with no shape
pages: Roadmap/Known-Limitations
by: Claude
---
- **The human base's face shapes finished, and 49 built-in expressions** (`assets/characters/human/face_shapes.py`, `mouth.py`; `core` `face.rs` `FACE_CONTROLS`; `anim` `face_play.rs` `BUILT_IN_EXPRESSIONS`): Paul (2026-12-23) found the expressions broken (a laugh with its eyes shut, a sad face with flat brows, grey teeth) and sent four sheets of 48 expressions to match. 13 standard controls had no shape and the squint dropped the upper lid; `face_shapes.py` remakes the brows and squint from more of MakeHuman's units, sculpts the cheeks, puff, sideways mouth and forward jaw, and adds `Mouth_Press`, `Chin_Raise` and `Neck_Tense` (after the first 48, so network indices keep their meaning); `mouth.py` warms the teeth and darkens the mouth with depth. 34 expressions added, the first 15 retuned. **Decision:** shapes the units don't have are sculpted falloffs, not new scans; the tongue stays unmapped. `docs/research/facial-animation.md`.
