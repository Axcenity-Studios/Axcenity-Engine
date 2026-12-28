---
date: 2026-12-28
by: Claude
---
- **Facial hair in Character Studio** (`assets/characters/human/beards.py`): a new Facial hair slot on the Hair page with two pieces of our own, a short full beard and a moustache. Each is a shell copied from the body's skin over a region of the face (the cheek line, the neckline under the jaw, round the lips), so it keeps the skin's joints and shapes and follows the face sliders and every expression. Strands are combed the way a beard grows (down on the cheeks and chin, back under the jaw, down and out on the moustache) and the full beard's stop at a trimmed neckline (`hair_strands.py` `neckline`). Stored small from the start (`pack_shapes.py`, groom version 2). `hair_thumbnails.py` frames facial hair by its own size. Drafts: one length each, no stubble layer under them yet.
