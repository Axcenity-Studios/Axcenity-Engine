---
date: 2026-12-29
history: Specialized editors (Tree Studio) The species' gallery pictures come with the editor
pages: Editor/Specialized-Editors
by: Claude
---
- **Tree Studio pictures ship** (editor `app/trees.rs`; `assets/trees/pictures/`): the 25 species' gallery pictures come with the editor in one small JPEG (`species.jpg`, with `species.txt` keying each to what it was drawn from), so the first gallery on a new machine is full at once. A species changed since is shown until it's drawn again; `draw_the_shipped_tree_pictures` (ignored, GPU) redraws the old ones.
