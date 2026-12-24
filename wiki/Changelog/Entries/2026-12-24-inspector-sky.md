---
date: 2026-12-24
---
- **Inspector overhaul batch (a): sky, weather and post effects** (`editor` `properties/presets.rs` `ATMOSPHERE`, `CLOUDS`, `GRADE`, weather header; `groups.rs` Height Fog and Snow sections, `is_advanced`, `hidden_by`, `plain_label`; `values.rs` scrub rules; `weather_inspector.rs` quick controls only when the Weather isn't selected; `editor-tools` `Edit::WeatherPreset`, applied with the Workspace's GlobalWind as one undo step). Rows shown by default: Atmosphere 11 to 4 + Advanced, plus Height Fog 2 + Advanced; Weather 13 to 5 + Advanced, plus Snow 3 + Advanced; Color Correction 13 to 6 + Advanced (7); Depth Of Field 8 to 6 + Advanced (2). `docs/editor/selection.md`.
