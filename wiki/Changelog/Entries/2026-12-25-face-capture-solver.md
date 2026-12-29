---
date: 2026-12-25
history: Face capture gains calibration and the solver onto face controls (stage C2)
pages: Architecture/System-Inventory
by: Claude
---
- **Face capture calibration and solver** (`facecap`): a performer holds a neutral face, 15 prompted faces and a slow head turn (about a minute), saved as a calibration; each picture is then fitted as a mix of those faces' moves (split by eyes, brows and mouth, and by side) and solved onto `FACE_CONTROLS`, eye turns in degrees and the head's turn, with the head turn's drift taken out, lids that follow the eyes not counted twice, lip seal, smoothing and a held then eased lost face. On 60 Humanoid renders with known controls it is closer than Google's own weights and than doing nothing, facing and turned. **Decision:** the face's own shape counts for more than Google's weights, which aren't proportional. `docs/research/face-capture.md`.
