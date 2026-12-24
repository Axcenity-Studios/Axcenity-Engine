---
date: 2026-12-24
history: Assets panel tiles show 3D assets as drawn pictures; hover shows them live and turning; Quick Look (Space) and the Depot's Look in 3D
pages: Roadmap/Known-Limitations
by: Claude
---
- **Pictures of 3D assets** (`editor` `asset_browser/pictures.rs`): model, prefab, built-in prop and model folder tiles show the asset drawn offscreen by the scene renderer on one background thread (its own renderer and assets, only tiles on screen, newest first), cached as PNGs in `.axcenity/previews/` keyed by the file's path, size and change time.
- **Live looks** (`asset_browser/look.rs`, `editor-tools` `ObjectViewer::view`): hovering a 3D tile (materials too, on a ball) shows it live and turning; Space or the menu's Quick Look opens a window to orbit, pan and zoom it. Each look reads its asset with fresh assets of its own, in the background, so nothing stalls a frame and big models aren't kept. The Depot's **Look in 3D** shows a model from the library (downloading it there first if needed) without importing it. Details: `docs/editor/assets.md` ("3D looks").
