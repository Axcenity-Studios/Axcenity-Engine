---
date: 2026-12-25
---
- **Road kinds keep their lane lines** (`editor` `app/road_panel.rs` `RoadOptions::line_markings`, `whole_lines`; `app/road_kinds.rs` `set_up_as_own_kind`): the Roads panel's options carry a road's whole-line `LineMarkings` changes (from the lane line tool), so **Use the selected road's options** and **Save as my kind…** keep them and roads drawn with them get the same lines. Changes along a stretch stay with their own road, after the kind's lines when it's made or updated as the kind. The options show them as **Changed lines** with **Clear**. `docs/architecture/splines.md`, Your own road kinds.
