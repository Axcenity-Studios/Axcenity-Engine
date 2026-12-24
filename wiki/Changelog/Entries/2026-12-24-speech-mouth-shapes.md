---
date: 2026-12-24
---
- **Speech mouth shapes and the smile's fold** (`crates/core/src/face.rs`, `assets/characters/human/face_shapes.py` version 4): five standard face controls after the others, so the wire indices keep their meaning: `Lip_Roll_Lower` (F, V), `Lip_Roll_Upper` (M, B, P) and `Mouth_Funnel` (SH, CH, J, R) for lip sync, mapped to ARKit's roll and funnel shapes, and `Smile_Fold_Left`/`_Right`, a corrective Happy drives with its smile that smooths the dent its shapes made beside the mouth's corner. The cheek's raise fades in farther from the eye, which took out a small sharp step under the eye seen from the side.
