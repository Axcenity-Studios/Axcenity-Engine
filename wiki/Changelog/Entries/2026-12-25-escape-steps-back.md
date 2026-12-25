---
date: 2026-12-25
---
- **Escape steps back one layer a press, and a right click ends a line** (`editor` `app/chrome/windows.rs` `shortcuts`, `app/edits.rs` `tool_armed`, `viewport.rs`, `viewport/floor_plan.rs`, `viewport/sketch.rs`): shared building-tool rules 3 and 4 (Paul approved the tools plan 2026-12-25). A typed number goes first, then the line being drawn, then the tool picked (Floor Plan and Sketch drawing tools now go back to their Select), and only then is the selection cleared (new: Escape with Select and nothing picked up deselects). A right click inside egui's click limits while a road, a run of walls or railings, a sketch shape or a measurement is drawn is that Escape; a right drag still looks around. `docs/editor/transforms.md`.
