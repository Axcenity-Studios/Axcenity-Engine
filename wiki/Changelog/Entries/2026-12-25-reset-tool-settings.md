---
date: 2026-12-25
---
- **↺ on Terrain Studio and Scatter settings** (`editor-kit` `widgets::name_with_reset`; `editor` `terrain_studio.rs` `field_reset`, `field_number`, `field_pair`, `field_property`, `field_properties`; `scatter_pane.rs`): every named setting of the Terrain Studio's tabs and the Scatter pane shows the changed bar and a ↺ after its name while it differs from how it starts, as Properties rows do; a click sets it back (Paul 2026-12-25: "for each setting ... a reset option"). Tool settings go back to the tool's own start, the generator to its preset's settings, and a layer's, Biome's, Scatter Rule's or the Terrain's water settings to their class defaults. Seeds keep no ↺. `docs/terrain.md`, `docs/editor/scatter.md`.
