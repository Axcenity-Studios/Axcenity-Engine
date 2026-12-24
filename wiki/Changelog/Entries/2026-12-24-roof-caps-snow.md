---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Roof caps in snow and weather** (`floor_plan/roofing.rs`, `renderer/snow_caps.rs`, `scene/aging.rs`): a roof covering's ridge and hip caps take snow as its slopes do (their sides face up as the slopes beside them, and the renderer now judges which of a model's faces look up at the model's own size, not squashed into the unit box), are tucked into both slopes by a skirt, and weather as the covering's material (a MeshPart whose model names one built-in Material ages as it). Natural slate varies slate by slate; corrugated sheet is softer and rusts at its laps, fixings and eave, with faint runs down the slope below some fixings and lap troughs. `PlanRoof.Covering` is now described for scripts.
