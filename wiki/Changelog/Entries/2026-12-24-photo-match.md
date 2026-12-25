---
date: 2026-12-24
---
- **Match Photo** (editor `photo_match.rs`, `app/photo_match.rs`): File ▸ Import ▸ Match Photo… draws a site photo over the Scene View with two red lines (world X), two blue (Z) and a dot to drag onto its edges, the dot marking any point of the model (typed, or the selection's nearest bottom corner); the vanishing points give the focal length and the way the camera looked, the camera height the scale, and Apply puts a "Photo Match" Camera there (one undo step) and looks through it with the photo over the scene. Turn Axes moves the Camera at once while looking through it. Drawn level (the Scene View doesn't roll). Tool windows can open at a set place (`ToolWindow::placed`). Tool comparison stage 5b. `docs/editor/photo-match.md`.
