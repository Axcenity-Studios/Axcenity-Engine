---
date: 2026-12-24
history: Splines and procedural: roads on embankments, bridges and in tunnels; levels
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Road heights and levels** (`procedural` `elevation.rs`, `paths.rs`, `junctions.rs`; `core` `SplinePoint.Elevation`; editor Roads panel Height row; stage 4 of the road tool plan): each SplinePoint says what holds a road up to the next point (Ground, Embankment, Bridge, Tunnel). Off the ground the road is at its curve's height, ramping from a Ground point. Where either road is off the ground, two roads only meet within 4 units of height, so a bridge passes over a road with no junction. Apply fills an embankment with sides sloping 1 in 2 and leaves the ground under a bridge or over a tunnel alone; behind a retaining wall it keeps the higher ground for the wall to hold. The Draw Road tool raises the next road (Raised, Bridge) or lowers it (Tunnel) by How high, with ramps at its ends as steep as its kind may climb. No deck, piers, portals or terrain holes yet. `docs/architecture/splines.md`, Height and levels.
