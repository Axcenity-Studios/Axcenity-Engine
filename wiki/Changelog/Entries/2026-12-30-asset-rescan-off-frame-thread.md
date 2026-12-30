---
date: 2026-12-30
---
- **The Assets panel's rescan reads the folders on a thread of its own** (`editor/src/asset_browser/rescan.rs`): the scan every 2 s that finds files another program added, renamed or deleted walked the project's assets, the global assets, each asset library and the custom folders on the frame thread, 1.4 to 1.8 ms each time in forest projects (release build, cloud). It now starts a thread and takes what it read a frame or so later, about 0.1 ms each on the frame thread. The first scan of a project, and one the editor asks for after changing files itself, are still read at once. Test editor `files_changed_outside_the_editor_show_after_a_scan_on_its_own_thread`. `docs/editor/assets.md`.
