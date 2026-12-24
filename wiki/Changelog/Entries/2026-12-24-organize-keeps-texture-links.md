---
date: 2026-12-24
history: Organize (now Move into Folders…) asks first, changes the saved world file too, leaves Tree Studio's bark alone; Put Back… mends projects it broke
pages: Asset-Pipeline/Importers
by: Claude
---
- **Move into Folders… keeps every texture link** (`project/src/organize.rs`, `editor` `app/organize.rs`): the Assets panel's Organize moved materials' loose maps on disk at once but changed only the open world, never its saved file, and never the models that name their textures themselves. Overgrown Street (2026-12-23) reopened with 48 missing maps: its terrain layers (world.json last saved before the click) and the bark of 16 Tree Studio trees. Now the button lists what goes where before anything moves; a move changes the open level's saved file too (only those path strings); Tree Studio's `assets/trees` maps are never offered; and a material stays where it is when anything would still name a map's old place (a glTF image URI, a relative path, an attribute). New copies are written before old files are removed. One undo step, as before.
- **Put Back…** (Assets panel warning row, Ctrl+K, `axcenity-editor --put-back-texture-maps <project> [--apply]`): moves maps an earlier Organize put in a folder back where the project still looks for them, with their sidecars and IDs, and removes the set if nothing uses it.
- Question boxes now scroll a long list instead of cutting it at six lines.
