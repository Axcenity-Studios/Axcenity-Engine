---
date: 2026-12-25
---
- **Built-in graphics draw a Retina screen at a standard screen's pixels; the Graphics page says what a preset leaves** (`render-types` `graphics.rs` `render_scale_on`, `editor` `settings/graphics.rs` `hand_set`, `viewport.rs`, `player` `window.rs`): on a card built into the processor, a screen with 1.5 or more pixels a point draws the scene at `1 / pixels_per_point` (half at least) and upscales it, unless a render scale is set. Under the presets, a line counts the settings set by hand that a preset doesn't change, with Use the preset for all. Paul's MacBook Pro (base M1, 2560 × 1600) drew a new project at 20 to 30 fps, with Medium picked over Reflections on Ultra and three ray traced effects on High. `docs/rendering/settings.md`.
