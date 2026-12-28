---
date: 2026-12-28
---
- **Extrude caps round holes** (`mesh_edit` `profile/extrude.rs`): a cap at a level whose sides were moved (a fillet or chamfer, a taper, a shell's floor or ceiling) used the flat shape's triangles, which turn over where an outline moves in and a hole out across a narrow band with closely spaced corner points; such a cap is now filled again from its own sides. Found as black slivers round a dryer vent's frame (PR 1811). Test `a_rounded_edge_round_a_narrow_frame_leaves_its_top_flat_and_unbroken`. `docs/editor/sketches.md`.
