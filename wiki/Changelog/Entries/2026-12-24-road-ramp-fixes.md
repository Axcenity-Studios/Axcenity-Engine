---
date: 2026-12-24
history: Splines and procedural: ramps stay put after Apply; barriers stand on level ground
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Road ramp and embankment fixes** (`procedural` `paths.rs`, `road_props.rs`; found by the bridges and tunnels work): a ramp that follows the ground now reads it past where Apply's sloped sides reach (`ramp_ground`), so applying no longer moves the line. Before, a fill ramp rose up to about 2 units, and a cutting down to a tunnel dropped under its own cut. On an embankment or cutting, Apply now holds the ground level out past the road's barriers and streetlight poles (`PathSettings::shelf`, `road_props::shelf_sides`) before the sides slope, so guardrail posts no longer hang over the slope. `docs/architecture/splines.md`, Height and levels.
