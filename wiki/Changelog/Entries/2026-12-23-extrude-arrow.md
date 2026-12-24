---
date: 2026-12-23
---
- **Extrude arrow on sketch solids** (editor `viewport/sketch/arrow.rs` (`ArrowInput`, drawn while a sketch item is selected, before the sketch's own handles), `viewport/pull.rs` `far_cap` and `take_typed` (shared with the Pull tool), `SketchAction::PullCap` applied through `EditorApp::pull`; `shown_extrude` moved from `app/sketches.rs` to `viewport/sketch.rs`). First step of making sketch modeling learnable from Paul's 2026-12-23 hand test: drag the arrow on the solid's top to set its Distance, the new Distance shown by it, typed distances exact, one undo step. `docs/editor/sketches.md`.
