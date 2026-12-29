---
date: 2026-12-29
history: Specialized editors (Tree Studio) Planted and scattered trees follow the species; the gallery shows at once
pages: Editor/Specialized-Editors
by: Claude
---
- **Trees follow the species, gallery at once** (editor `app/trees.rs`, `app/session.rs`, `app/terrain/built_in.rs`; `mesh_edit` `write_objects_glb_by`; `assets/trees/shipped-recipes.txt`; `scripts/tree-recipe-history.py`): opening a project replaces each built-in tree recipe an older editor wrote and nobody changed with today's species, and grows again a built-in tree's model from an older generator, on a thread, so a generated forest shows the current birch. A recipe someone changed is kept. The Tree Studio's gallery shows each card's kept picture at once and redraws only a tree that changed, and its pictures survive editor updates.
