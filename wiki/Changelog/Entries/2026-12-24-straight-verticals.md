---
date: 2026-12-24
---
- **Straight verticals** (`render-types` `Camera::straight_verticals`, `scene` `CameraView::with_view`, editor viewport bar): two-point perspective for the editing camera. It's drawn level with its lens shifted (an off-centre `Projection::Angles`) so upright lines stay upright as you look up or down, and clicks, handles and brushes use the same view. Steeper than 65 degrees it tilts as usual. **Decision:** a button of its own, beside Sketch, off by default and not saved; never applied to the game's camera in Play. `docs/editor/shell.md`.
