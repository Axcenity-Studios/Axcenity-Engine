---
date: 2026-12-23
---
- **Swept handrails break too** (`mesh_edit` `pieces_of_mesh_part`; `procedural` `breakable.rs`): once handrails became swept MeshParts, a breakable plan's handrails got no Fracture and `a_breakable_plans_glass_doors_and_railings_get_fractures_with_pieces_in_memory` failed on main. Their pieces are now cut from the in-memory model, named by a hash of its shape, as the counted `:runtime/swept<N>` name differs between devices.
