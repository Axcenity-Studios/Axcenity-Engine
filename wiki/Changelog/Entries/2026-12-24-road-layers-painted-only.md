---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **A road no longer spreads gravel over the whole terrain** (`editor` `app/roads.rs` `add_path_layers`; Paul 2026-12-24 19:30Z): the Gravel (or Dirt) layer a road adds for its shoulder used to come with the built-in layer's own rule, so gravel grew in patches across the whole terrain (Dirt on every slope). It's now painted only, and shows only where Apply paints the shoulder. Test `a_road_changes_the_ground_only_along_itself` also checks that Apply changes no height or paint past its reach. Notes in `app/roads.rs` `add_path_layers`.
