---
date: 2026-12-24
history: Object Viewer, tile pictures and Quick Look frame small and flat models tightly; a model that can't be drawn shows a warning, not an endless wait
pages: Roadmap/Known-Limitations
by: Claude
---
- **Tighter framing** (`editor-tools` `Orbit::fit_box`, `ObjectViewer::frame`): the Object Viewer, Quick Look, the hover view and the Assets panel's 3D pictures fit the object's box as the camera sees it, instead of its bounding sphere with a 0.25 minimum, so a grass tuft or a plank fills the view. Picture version 2, so cached pictures are drawn again.
- **Broken models say so** (`asset_browser/pictures.rs` `Pictures::failed`, `broken_badge`): a 3D tile whose picture couldn't be drawn shows its icon with a warning sign, and its tooltip gives the loader's reason. Found on the Fedora PC's GPU check of PR 1382 (Overgrown Street's trees missing bark textures).
