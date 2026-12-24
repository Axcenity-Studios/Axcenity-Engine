---
date: 2026-12-24
---
- **Model Studio text stays inside the window** (`editor-model-studio` `surface.rs`, `validation.rs`, `view.rs`, `lib.rs`; new test `panel_fit_tests.rs`; Paul's 2026-12-24 review): Surface & Physics rows wrap (fixed name and value widths, Override under the value when narrow), Edit mode's select buttons go to the next toolbar row via `responsive::room_for`, the checks bar's height is measured each frame (egui temp data, at least 30 pt), the view hint wraps 8 pt in from both sides, and the inspector uses egui's solid scroll bars. The test draws the tab at 1000x700 and 1280x720 in Object, Edit and Sculpt and fails on any text past the window.
