---
date: 2026-12-24
history: Splines and procedural: boardwalk railings, posts and board gaps
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Boardwalk railings and board gaps** (from Paul's look at the Roads panel): TerrainPath `BoardwalkRailing` (`Enum.TerrainPathBoardwalkRailing` None, Posts, Railing; `paths::Railing`), `RailingPostSpacing` and `PlankGap`. `roads.rs` `railings` sweeps 140 mm posts (600 mm, or 1.07 m for a railing), an edge board, and a railing's cap rail and two rails along each edge between junctions, all colliding ("BoardwalkPosts", "BoardwalkRails"); `boards` takes its gap from `PlankGap`. The Roads panel's `boardwalk_options` shows Edges, Post spacing and Gap between boards (mm) for a Boardwalk, which starts with a railing; saved boardwalks default to None. `docs/architecture/splines.md`, Pieces and Roads panel.
