---
date: 2026-12-25
---
- **Rain is heard indoors, and on an imported house's windows** (`physics` `faces.rs` `raycast_faces`, `sim` `rain_surfaces.rs` `is_glass`, `core` `sound/rain.rs` `is_glass_name`, `audio` `Outside::weather_walls`): Paul found the rain nearly silent inside Overgrown Street's houses and their windows not heard as glass. The rain's rays now meet a MeshPart at its drawn triangles and read the model's own material there, so a see-through or glass-named material (or one its `GlassMaterials` attribute names) is a window and a roof sounds like its shingles or tin; shut in, the weather is muffled as through 0.85 of a wall, not two, so a downpour is clearly heard drumming on the room. `docs/scripting/api-sound.md` (What the rain falls on).
