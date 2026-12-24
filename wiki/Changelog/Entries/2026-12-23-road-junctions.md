---
date: 2026-12-23
history: Splines and procedural, Known limitations: roads meet in junctions
pages: Engine-Systems/Splines-and-Procedural, Roadmap/Known-Limitations
by: Claude
---
- **Road junctions and crossings** (`procedural` `junctions.rs` `layout`, `meet_majors`; `roads.rs` `junction_pieces`): paved TerrainPaths that meet make a T-junction or a crossing. The wider road carries through (then the one with curbs, then the longer) and opens its curb and edge line at the mouth; the other follows its height, sinks under its surface, stops its paint at a stop line (with a zebra crossing when `Crosswalks` is on, as on the Street preset) and lays rounded corners with curb returns and sidewalks. Moving either road remakes the junction. **Decision:** junctions are worked out by each road from the others (no junction instance is saved), so placed roads keep working and every device makes the same. `docs/architecture/splines.md`, Where roads meet.
