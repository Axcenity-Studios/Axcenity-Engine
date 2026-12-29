---
date: 2026-12-29
pages: Engine-Systems/Lighting-and-Atmosphere
by: Claude
---
- **Light bounced round a room** (Paul's dark rooms, 2026-12-29). With ray traced GI off, a white room with a window was lit only by the sky carried in through its openings, about a real room's daylight factor, and read blue-black inside. The new Lighting `RoomBounce` (on by default) finds the rooms on the weather field's cells round the camera, their walls, floors, ceilings and openings, and bounces the light that comes in (the sky through windows and doors, the sun's patch where it lands, each lamp's light) round each room by its own average albedo, stronger near where it lands, through open doorways into the next room, eased over 0.6 s so a shut door dims the room. Porches, carports and sealed rooms get none, and nothing shows outside. About 0.1 ms a frame on the CPU. `docs/rendering/sky.md`.
