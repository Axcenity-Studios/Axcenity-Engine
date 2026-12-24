---
date: 2026-12-24
history: Object Viewer, tile pictures and Quick Look frame small and flat models tightly, and sparse ones such as grass clumps by what's drawn; a model that can't be drawn shows a warning, not an endless wait
pages: Roadmap/Known-Limitations
by: Claude
---
- **Tighter framing** (`editor-tools` `Orbit::fit_box`, `ObjectViewer::frame`): the Object Viewer, Quick Look, the hover view and the Assets panel's 3D pictures fit the object's box as the camera sees it, instead of its bounding sphere with a 0.25 minimum, so a grass tuft or a plank fills the view. - **Fit to what's drawn** (`asset_browser/pictures.rs` `drawn_bounds`, `Orbit::fit_drawn`, `ObjectViewer::set_drawn_fit`/`set_drawn_room`): a sparse object (grass clumps' see-through cards) is drawn, compared with the empty backdrop, and drawn again moved in on what shows, up to three steps; the steps are cached beside the picture (`.fit`) and the hover view and Quick Look start from them with a fifth more room. On the Fedora PC, Overgrown Street's grass clumps went from about a quarter of their tiles' height to 62-83%. Picture version 3, so cached pictures are drawn again.
- **Broken models say so** (`asset_browser/pictures.rs` `Pictures::failed`, `broken_badge`): a 3D tile whose picture couldn't be drawn shows its icon with a warning sign, and its tooltip gives the loader's reason. Found on the Fedora PC's GPU check of PR 1382 (Overgrown Street's trees missing bark textures).
