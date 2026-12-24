---
date: 2026-12-24
---
- **Properties layout fixes from Paul's gallery review** (`editor` `properties.rs` `object_control` keyed by property, Attributes Add row right-to-left; `properties/values.rs` `axis_columns`; `editor-kit` `responsive::form` clips to its right edge). A GearConstraint's two joint lists no longer clash on one egui ID; vector axes sit on one line in equal columns (no wrap, and no stacking in a grid's sizing pass, which would leave the row tall); the + Add button and tag box end inside the panel. Test `layout_fix_tests`. `docs/editor/selection.md`.
