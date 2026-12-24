---
date: 2026-12-24
---
- **Rain sounds like what it falls on** (`sim` `rain_surfaces.rs` `RainSurfaces`, `core` `sound/rain.rs` `RainMix`, `audio` `weather.rs` `DROP_SOUNDS`): Paul asked for rain on metal, glass and other materials to sound different. 24 rays down round the listener (4 a frame) find the leaves, part (`FootstepSurface`, material variant, `Material`; glass and ice apart), ground layer or water each drop strikes, nearer spots and a roof overhead counting most; each drop then picks a surface by those shares and sounds its own: a splat on stone, a ringing ping on metal, a high tink on glass, a knock on wood, a crackle in leaves, a muffled patter on soft ground, a rising plop in water. `WeatherSounds::step` now takes the Assets. `docs/scripting/api-sound.md` (Weather sounds).
