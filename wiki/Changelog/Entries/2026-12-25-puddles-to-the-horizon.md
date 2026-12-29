---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Puddles reach the horizon, and they're less of a mirror** (`render` `lighting.wgsl` `weather_wet`, `puddle_at`, `puddle_in`, `water_on_lows`, `weather_hollows`, `weathered_lying`; Paul 2026-12-25: "at certain angles it can be noticed if the camera is zoomed out", "super reflective like a mirror"): puddles and gathered water no longer fade out between 80 and 150 units from the camera, which from high up drew a ring round it and left a zoomed-out view dry. They stand as far as the wet film shines, their edges softening from 40 to 220 units off (`PUDDLE_REACH`, `PUDDLE_BLUR`) and their finest noise and floating bits fading. The far field's hollows hand over to noise patches over its last 48 cells (`HOLLOW_HANDOVER`, was 12). A puddle is rougher at its thin edge, up to 0.32 (`PUDDLE_SHALLOW`), and the prepass now marks its rough patches and edge too, so screen-space and traced reflections blur with them (`puddle_roughness`; a rougher calm, 0.13, spread a sun high overhead into a white glare), and in a wind it ripples, so reflections waver (`puddle_ripple`, `PUDDLE_RIPPLE` 0.03 at `GlobalWind` 6 or more; none in still air). `docs/rendering/weather.md`.
