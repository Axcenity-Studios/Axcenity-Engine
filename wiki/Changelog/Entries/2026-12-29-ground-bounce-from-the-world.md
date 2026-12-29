---
date: 2026-12-29
pages: Engine-Systems/Lighting-and-Atmosphere
by: Claude
---
- **The ground's bounced light comes from the real ground** (the road thread's noise wall, 2026-12-29). A wall in the shade drew blue-black: the light bounced up from below came from Lighting's fixed `GroundColor`, a dark grey of about 10% albedo, whatever the wall stood over. With the new Lighting `GroundFromWorld` (on in new projects; older worlds keep their look until it's turned on) the bounce takes the average colour of what's drawn under the weather's sky grid round the camera (each part's material, each terrain chunk's layers), eased over about 2 seconds as the camera moves from grass to a road or sand, so a shaded wall is lit as brightly and warmly as its ground makes it. `GroundColor` stays as the fallback when the grid isn't kept. `docs/rendering/sky.md`.
