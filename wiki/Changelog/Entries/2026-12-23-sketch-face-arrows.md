---
date: 2026-12-23
---
- **The extrude arrow on any face of a sketch solid** (editor `viewport/sketch/arrow.rs`: with the Select tool `ArrowInput::input` stands on the solid's face under the mouse (`pull::face_under`, owned caps and sides, anchored at the outline's middle, kept while the mouse is on its arrow), side faces lit and labelled with the moved distance; pulls go through `SketchAction::PullCap` and `EditorApp::pull`'s Side target). Width, depth and radius handles without the Pull tool, from the sketch usability plan (stages 4 and 5). `docs/editor/sketches.md`.
