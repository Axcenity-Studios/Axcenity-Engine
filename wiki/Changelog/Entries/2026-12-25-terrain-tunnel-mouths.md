---
date: 2026-12-25
history: Terrain page notes tunnel mouths and the Tunnel Mouth tool
pages: Engine-Systems/Terrain
by: Claude
---
- **Tunnel mouths: a clean opening cut into a hillside** (`terrain` `mouth.rs` `Mouth`, `MouthCut`, `plan`, `write`, `cut`; `editor` `app/terrain/mouths.rs`, `terrain_studio/mouth.rs`): a level cutting in front of the face, its sides sloping back at 1 in 2, the hill left standing behind it as an upright portal face, and the cells across the opening holed. It only lowers or holes the ground, so cutting the same mouth again changes nothing and a road's raised fill is never undone. The Terrain Studio's Tunnel Mouth tool takes one click at the foot of a slope, finds the face uphill where there's room over the opening, and shows the cutting and the opening in blue first. **Decision:** one mouth cut for every tunnel (agreed with the road bridges and tunnels thread, which may move its road portals onto it). `docs/terrain.md`.
