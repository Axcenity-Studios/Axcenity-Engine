---
date: 2026-12-24
by: Claude
---
- **Floor plans: flashing painted, not bare metal** (`procedural` `floor_plan/roof_creases.rs` `flashing_look`). Skylight, valley and break flashing use a satin Plastic in the roof's colour instead of shiny `Material::Metal`, which mirrored the sky and read as a saturated blue strip in the first GPU renders of PR 1365's skylight flashing (radv, on 20° and 50° roofs). `docs/editor/floor-plans.md`.
