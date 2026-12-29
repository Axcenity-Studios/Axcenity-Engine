---
date: 2026-12-29
---
- **Clearer scene settings with nothing selected** (`editor` `weather_inspector::show_scene`, `climate_inspector`): the two help lines around the time dial are one line that follows the Day and night switch ("The time stays at 10:16 while you play" / "Time passes while you play"); the weather section is just "Weather" with its presets (the one in use lit) and no particle row or Weather Enabled box, since a preset turns the weather on by itself and Clear turns it off; the surface tools stay in the full Weather & Surface Detection section. Snow Depth shows the project's length unit instead of "st" (`lengths::unit`), and the built-in environment presets read "Snow Day" and "Snow Night". Test `a_weather_preset_turns_the_weather_on_by_itself`. `docs/editor/shell.md`.
