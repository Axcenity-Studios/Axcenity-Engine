---
date: 2026-12-29
---
- **Tools and Snap on the Scene View's bar** (`editor` `app/viewport_bar.rs` `snap_buttons`, `look_button`; `app/chrome/toolbar.rs` `snapping_grid`, `RibbonGroup::Pivot`): layout A, second cut at the "infinite switchboard". Select, Move, Resize, Rotate and Transform moved from the Create tab's ribbon onto the Scene View's bar, so they show in every mode. The ten-control Snapping group became one Snap switch with the grid step beside it and the rest in its popup; Collision Groups… moved to Test ▸ Check. Shaded, Wireframe, Sketch and Straight verticals are one button. The Tools and Snapping groups stay for custom tabs. `docs/editor/shell.md`.
