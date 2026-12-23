---
date: 2026-12-23
history: Surface paint on floor plan walls: Rendering and Splines-and-Procedural notes
pages: Engine-Systems/Rendering, Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Surface paint on floor plan walls** (new `procedural` `paint_frame.rs`; `core::spline` `kept_in_generator`, `made_children`, `kept_children`; `PaintMask::resampled`, `PaintMask::over`; Paul 2026-12-23, scene paint stage 3). **Decision:** a generator's SurfacePaint is its own, not something it made: `Generators::update`, Bake and collaboration's hosted world use `made_children`, saves and the Explorer `kept_children`, so paint stays as a plan remakes a wall. A PlanWall's paint lies in the wall's frame (X along it from its middle), so every piece round its doors and windows shares one paint and the brush and scripts paint the wall as one. **Decision:** a PlanRoom's PaintWalls is no longer 0.04-deep strips but the wall's lowest paint layers (`room_fills`, one SmoothPlastic layer per colour), drawn under its brushed paint, so it follows the rooms and needs no saved data or migration. Bake gives each piece its own SurfacePaint with the mask resampled into the piece's frame (`carry`). See [Rendering](../../Engine-Systems/Rendering.md).
