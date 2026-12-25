---
date: 2026-12-25
history: Terrain page notes grading and Blend into Terrain's sloped sides
pages: Engine-Systems/Terrain
by: Claude
---
- **Grading: level pads and ramps with sides that slope back to the land** (`terrain` `grade.rs` `Grade`, `Footprint`, `Sides`, `plan`, `apply`, `plan_by`; `procedural` `footprint.rs` `blend_footprint`): ground is cut and filled to a footprint's design, and outside it may differ by one unit of height for each 2 across (the 1 in 2 of road embankments), so a pad on a hillside gets a bank behind and a slope in front that end where they meet the land. `plan` returns the new heights and the earth moved without changing anything, for previews. Blend into Terrain now uses it: its ground no longer fades over a fixed 6 units, which left a cliff on any real slope. **Decision:** grading lives in the terrain crate, shared by the coming Grade tool, rivers, coasts and other threads' bridge ends and rail beds. `docs/terrain.md`.
