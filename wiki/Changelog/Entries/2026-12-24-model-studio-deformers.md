---
date: 2026-12-24
---
- **Model Studio Bend, Twist, Taper and Lattice** (new `mesh_edit` `modifiers/deform.rs`, `ModifierKind::{Bend, Twist, Taper, Lattice}`, `lattice_points`, `resize_lattice`, `mesh_bounds`; `editor-model-studio` `lattice.rs` `LatticeEdit`; Paul 2026-12-24, tool comparison stage 8; `docs/editor/model-studio.md` Modifiers): four modifiers that only move vertices. Bend curls the mesh round an arc along an axis from the low end of its box, Twist turns it round its middle line, Taper scales it toward the high end, and Lattice drags it with a grid of 2 to 6 points per side by Bézier weights. Edit Points on a Lattice's card drags its points in the view (Shift picks more) as one undo step a drag.
