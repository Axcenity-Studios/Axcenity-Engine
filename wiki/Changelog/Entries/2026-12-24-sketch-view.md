---
date: 2026-12-24
---
- **Sketch view** (`render` `renderer/sketch.rs`, `sketch.wgsl`, `DebugView::Sketch`; editor viewport bar): a debug view that draws the scene as an architect's hand sketch: white clay on paper, softened by ambient occlusion, with pen lines along outlines and creases (found in a capture of depth and the faces' own normals) that run a few pixels past their ends. One click from the viewport bar's pencil button; like every debug view it costs nothing while it's off. `docs/rendering/performance.md#sketch-view`.
