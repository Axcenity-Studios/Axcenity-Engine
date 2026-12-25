---
date: 2026-12-24
---
- **Delineator posts and snow poles along roads** (`procedural` `road_props/delineators.rs`): TerrainPath `Delineators` (`WhitePosts`, `YellowPosts` or `SnowPoles`), `DelineatorSides` and `DelineatorSpacing` (140 units, 50 m on the straight, closer on curves at the MUTCD's 3√(R − 50) feet). Flexible posts are 1.23 m tubes on a rubber base with three reflective bands; snow poles are 1.83 m orange fibreglass rods. They stand only on sides without a barrier, and the Roads panel has an Edge posts row. Behaviour: `docs/architecture/splines.md`.
