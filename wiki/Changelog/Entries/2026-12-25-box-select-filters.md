---
date: 2026-12-25
---
- **Box Select button, plain drags and filters** (`editor` `viewport/box_select.rs`, `viewport/box_filter.rs`, `app/viewport_bar.rs`; `scene` `parts_wholly_in_screen_box`): Paul couldn't find the Ctrl+Alt box and wanted filters. A plain Select-tool drag from empty space now draws a box, and a Box Select button on the Scene View bar makes every drag draw one. Shift adds and Ctrl takes away, as clicks do, and what the box would pick lights up while it's drawn. A funnel menu picks the kinds a box takes (parts, models, buildings, roads, plants, characters, lights, joints, the rest), touching or wholly inside, and optionally clicks too; it's remembered between sessions. `docs/editor/selection.md`.
