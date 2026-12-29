---
date: 2026-12-29
history: Specialized editors (Tree Studio): a project's unchanged built-in tree maps are brought up to date
pages: Editor/Specialized-Editors
by: Claude
---
- **Older projects get redone tree pictures** (`editor` `app/trees.rs` `texture_maps`; `assets/trees/textures/shipped.txt`, `scripts/tree-texture-history.py`): when a tree is grown in a project, a bark or leaf map there that is exactly a version an older editor wrote is replaced by the current picture; a map anyone changed is kept. Before, every map already there was kept, so a project made before the birch bark was redone kept its grey bark. `docs/editor/building.md` (Inserting a tree).
