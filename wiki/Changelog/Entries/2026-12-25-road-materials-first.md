---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Materials are added before they're drawn** (`editor` `app/project_materials.rs`): one step in `generate_frame`, straight after the generators run, writes every built-in material a changed instance's MaterialVariant names (road surfaces, roadside steel, concrete and plastic, roof coverings, wall finishes) into the project before anything draws, so a first road no longer logs "material not found" errors. Output gets one line per tool ("Added 3 materials for roads to this project."), and the file watcher doesn't print "Reloaded" for the editor's own writes. It replaces the street and roadside installers, which ran after drawing and once a second.
