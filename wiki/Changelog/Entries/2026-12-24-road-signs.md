---
date: 2026-12-24
history: Road signs: a RoadSign with 33 MUTCD faces, real wording you type, punched posts, clamps and street name blades
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **RoadSign** (`procedural/src/signs.rs`, generator): Insert ▸ Road Sign, facing the camera. Faces drawn in memory by `signs/canvas.rs` (ab_glyph rasterizer, Overpass Bold) after the MUTCD sign book (`signs/faces.rs`, 33 kinds: regulatory, warning, work zone, guide, crossbuck), with typed speeds, streets and route numbers, plaques and two-faced street name blades. Plates are 0.080 in aluminium with rounded corners and retroreflective sheeting (`Reflectivity`); posts are a punched U-channel, a perforated square tube in a sleeve, a pipe with band clamps or a 4x4. One MeshPart with far copies; no Bake (in-memory faces). Details: `docs/editor/traffic-control.md`.
