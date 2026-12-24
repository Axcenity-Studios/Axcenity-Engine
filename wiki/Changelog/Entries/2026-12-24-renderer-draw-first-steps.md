---
date: 2026-12-24
by: Claude
---
- **`Renderer::draw`'s first steps are methods of their own** (`crates/render/src/renderer/scene.rs`). `draw` went from 2,506 lines to 2,314, and four early steps now have their own name and doc comment. `fit_targets_to` keeps the frame's targets for what it draws. `prepare_probes` brings the camera's reflection probe, the reflection probes, the light probe volumes and their GI up to date, and returns the camera probe's face plan and ray traced GI's batch. `light_sky` puts the sky's light, colors, stars and picture dimming into the frame uniform. `keep_volumetric_fog` makes or drops the volumetric fog's pass. The code moved as it was: `prepare_probes` takes the planned lights as `lights`, and `scene.rs` imports `SkyLook`. No behaviour changed.
