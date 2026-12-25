---
date: 2026-12-25
---
- **A selection box picks joints, gears, movers and every kind of scene object** (`editor` `viewport/box_select.rs` `Viewport::markers`, `constraints.rs` `marker_point`): Paul found Ctrl+Alt+drag left out roads and joints. Joints, movers and GearConstraints have no body, so a box now picks them by the middle of what they join; splines along their curve; Checkpoints, decal boxes and empty floor plans by their Position; Attachments and spatial Sounds by their markers while their overlay shows them. It also works with the Draw Road tool on. A selected gear is drawn between its joints. `app/box_select_tests.rs` boxes each kind of object that can be put in a scene so none is left out again. `docs/editor/selection.md`.
