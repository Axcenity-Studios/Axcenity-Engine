---
date: 2026-12-25
---
- **Shift moves freely and Ctrl+drag copies in the Scene view** (`editor` `viewport/input.rs`, new `app/copy_drag.rs`, `editor-tools` `shortcuts.rs` `CopyWhileMoving`): shared building-tool rule 7 (Paul approved Shift as the free key everywhere, 2026-12-25). Moving a part with Shift held lets go of snapping (it was Ctrl); a move let go with Ctrl held leaves the original and puts a copy where it went, one undo step "Copy …", ready for `x5` arrays. `Duplicate` and the copy share `EditorApp::make_copies`. `docs/editor/transforms.md`.
