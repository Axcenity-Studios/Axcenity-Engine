---
date: 2026-12-24
by: Claude
---
- **Closed rooms are dark with ray traced GI off** (`render` lighting.wgsl `sky_open`; `scene` `weather/roof_drift.rs`, `weather.rs`; Paul's closed-room ablation audit, 2026-12-24). Under a roof the sky's light and the flat ambient were a flat 15% of the open sky's whatever walls stood round (`SKY_UNDER_ROOF`, removed), so a sealed room or attic glowed sky blue; now only what the drift rays from the floor see of the sky counts. Those rays are cast both ways, since one starting in a wall passed out through it unmet and lit a stripe down each corner of a closed room. The roofs are kept with `SkyOcclusion` off too, for ray traced GI's doubted share. Details: `docs/rendering/sky.md`, `docs/rendering/weather.md`.
