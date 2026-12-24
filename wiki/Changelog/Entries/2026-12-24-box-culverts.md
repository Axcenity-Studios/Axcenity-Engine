---
date: 2026-12-24
---
- **Box culverts** (`procedural` `structures/culverts.rs`, `TerrainPath.Culverts`): a road on an embankment or a ramp's fill can lay a precast concrete box culvert at each low point it crosses (Kit 3 of Paul's road asset sheet, concrete box culvert and drainage): a box 1.2 m to 3 m high sized to the fill, a headwall, wing walls flared 30° and a concrete apron with a cutoff wall at each end. Where they go is read from the ground at the foot of the fill's slopes, which Apply never changes, so the road finds the same culverts before and after Apply; Apply lowers each apron's ground and holes the cells across each mouth. `docs/architecture/splines.md`, Structures.
