---
date: 2026-12-25
by: Claude
---
- **Shaded walls under a floor plan roof are no longer near black, and characters cast no second shadow** (`scene` `weather/roof_drift.rs` `update`, `weather.rs` `past_movers`, `edits_since`, `SkyGrid::refresh`; `render` lighting.wgsl `weather_cell_sky`; Paul's small house, 2026-12-25). The weather field's look under roofs met a floor plan roof's own deck 0.16 under its covering and read every roof cell as a wall, so a house and its eaves took none of the sky. It now reads through up to 6 layers from no higher than 2 units over the camera's eye, keeps the sky's share toward each side for walls, passes low tops (sills, benches) with the whole sky, passes characters and loose parts, and casts again at once the cells under anything added, moved or deleted. Details: `docs/rendering/sky.md`.
