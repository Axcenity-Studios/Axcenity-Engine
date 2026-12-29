---
date: 2026-12-25
---
- **Properties says when you're playing** (`editor` `properties.rs` `play_notice`, `climate_inspector.rs` `lighting_clock`): during Play, Properties opens with a "You're playing" line and a Stop button, saying that changes are undone at Stop unless pinned and that the presets and the Day and Night, Climate, Weather, Water and Camera tools wait until Stop. Lighting's Day and Night section keeps its switch and quick settings in Play, greyed out, and with no Climate shows Lighting's own time of day on the dial (draggable while editing) instead of one line of text (Paul 2026-12-25: the section looked empty in Play). `docs/architecture/play-mode.md`, `docs/rendering/climate.md`.
