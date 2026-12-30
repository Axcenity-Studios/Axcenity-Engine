---
date: 2026-12-30
---
- **A road's most used settings and kinds come first** (`editor` `properties.rs` TerrainPath block, `app/road_panel.rs` `kind_tiles`, `MOST_USED_KINDS`): in the town block walk Width, the crosswalks ("Zebra crossings", under More options) and Footpath (tenth of fifteen kind tiles) were never found. Properties now leads with Width, Lanes Each Way, Sidewalk Width and Crosswalks, then six kinds with the rest under More kinds; the Roads options show Crosswalks with the simple rows. There is still no parking lane on roads. Test `a_picked_streets_width_and_crosswalks_lead_and_footpath_is_among_the_first_kinds`. `docs/architecture/splines.md`.
