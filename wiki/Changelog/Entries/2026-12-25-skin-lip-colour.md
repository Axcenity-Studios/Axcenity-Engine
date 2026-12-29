---
date: 2026-12-25
---
- **The light skins' lips deepened** (`assets/characters/human/lips.py`, `skins.py`): MakeHuman's light skins painted the lips 20 to 30 % lighter than Paul's reference faces (against the cheek), and in a smile the upper lip faded into the skin. `lips.deepened` takes each skin's lips, found by their redness round the mouth's place on the shared texture coordinates, to 0.8/0.68/0.72 of their colour; a skin whose lips aren't redder than its skin (the darker ones) is left. `skins.write` calls it; the ten light skins in `skins/` are redone once. `assets/characters/human/README.md`.
