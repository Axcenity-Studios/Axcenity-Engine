---
date: 2026-12-30
---
- **Face handles back on the skin** (`assets/characters/human/face_handles.py`): the build put Character Studio's face handles on MakeHuman's skin, and the later rest-face steps (`awake.py`, `lips_back.py`) moved the mouth, lips and cheeks out from under them, so the lower lip's handle stood 6.6 mm in front of the skin, the upper lip's 4.9 mm and the mouth's corner 3.2 mm, and the mouth's width was 0.7 mm short of its drag. Each handle now sits on the finished skin's nearest corner and its sliders are measured there. The player's `handle_tests` pass again.
