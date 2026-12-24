---
date: 2026-12-23
---
- **Drag an extrude into a part to cut it** (editor `viewport/pull.rs` `turns_into_cut` (the Distance crosses the sketch and a ray from the shape's middle meets a solid within 0.25 beyond the plane, the sketch's own bodies skipped), `app/pull.rs` cap pulls set Operation Cut and cut the reached parts in the same step, `viewport/sketch/arrow.rs` red preview reading "Cut"). Fusion 360's auto-cut, agreed in the sketch usability plan. `docs/editor/sketches.md`.
