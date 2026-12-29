---
date: 2026-12-29
---
- **Garage door hardware inside** (`procedural` `floor_plan/openings/garage.rs`, after the coordinator's review of the sectional garage door): the tracks are steel channels (`Sectional::channel`: a web and two flanges per piece), hung from the ceiling by strips and a crossbar; hinges across each joint and brackets on the bottom and top edges ride with the sections, with a nylon roller on a stem in each track at every joint and edge (`Sectional::riding`); the torsion shaft reaches past the tracks to two cable drums, its spring a swept coil (`coil_block`, `fixture_shapes::tube`) between winding cones, and lift cables run from the drums to the bottom brackets. Round parts share one solid each (`round_solid`). `docs/editor/floor-plans.md`.
