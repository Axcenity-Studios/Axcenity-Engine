---
date: 2026-12-25
history: Face capture reaches the editor: the Mocap view's Face camera (stage C3)
pages: Architecture/System-Inventory
by: Claude
---
- **Face camera in the Mocap view** (`camera`, `facecap`, `editor`): a new `camera` crate lists webcams and gives their pictures (its own V4L2 capture on Linux, so no libclang at build time; `nokhwa` on Windows and macOS). The Mocap view's Face camera downloads Google's face models once, tracks on its own thread, walks the performer through calibration over the preview and shows the character copying the face live (a FaceControls of the preview's own, the head through `anim::HeadTurn`). Recordings save as a `.facetake` (tracked points and the solved face, never pictures) and a property clip keying `FaceControls` and the neck and head. **Decision:** takes keep what the tracker saw, so they can be solved again; clips are the way they play until `FaceState` plays takes (C3b). `docs/research/face-capture.md`.
