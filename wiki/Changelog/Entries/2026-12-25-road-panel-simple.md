---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **A simpler Roads panel, with a reset on every setting** (`editor/src/app/road_panel.rs`): the main rows first and the finer ones under two More options (`RoadDrawSettings::more_drawing`, `more_options`), and every setting's name drawn with `widgets::name_with_reset` against `RoadOptions::of(kind)` or `RoadDrawSettings::default()`.
