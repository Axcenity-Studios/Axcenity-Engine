---
date: 2026-12-24
---
- **Floor plans: flat roof parapets, shed roof edges and break flashing** (`procedural` `floor_plan/roofs.rs` `parapet_blocks`, `shed_edges`, `roof_creases.rs` `break_flashing`): a flat roof stands inside a parapet (PlanRoof `Parapet`, 1.5 over the deck; 0 for the old slab and fascia) in the walls' outside look under a metal coping, with a scupper and a downspout (`roof_edges::downspout`) at one corner; a shed roof's low eave gets a gable roof's fascia, gutter, downspouts and soffit, and a fascia board runs up its rakes and along its high side; a metal curb runs along a mansard's top edge and a gambrel's knee; a Dutch gable's gables start lower (0.2), out at its ends. `docs/editor/floor-plans.md`.
