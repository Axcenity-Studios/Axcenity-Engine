---
date: 2026-12-31
by: Claude
---
- **Which lamps get shadow maps** (`render` `renderer/lamp_choice.rs`, `plan_lights_kept`; `scene` `lights::carried`): the few lamp shadow layers (Medium 2 spot and 1 point, High 4 and 2, Ultra 8 and 4) went to the nearest shadow-casting lamps, so a lamp upstairs or behind a wall took the map from the lamp in view and shadows popped as the camera moved. Lamps now score by the light they put on screen (brightness, screen share of their tiles, distance for their range, twice in view, a tenth in another floor plan room), keep their layers until a newcomer scores 1.5 times as much for 0.5 s, and fade over 0.25 s when a layer changes hands (`LightRaw::room[1]`). Carried or driven lights always keep theirs. `AXCENITY_NEAREST_LAMP_SHADOWS=1` compares. `docs/rendering/lights.md`.
