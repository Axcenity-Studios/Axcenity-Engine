---
date: 2026-12-23
by: Claude
---
- **The block editor's `block_editor.rs` split into three files** (`crates/editor/src/block_editor/`). It went from 4,057 lines to 667. Which category each block and reporter belongs to, with its colour, name and icon (`Category`, `block_category`, `reporter_category`, `block_icon`, `reporter_icon`), is now `categories.rs`. What pieces each block is drawn from (`Filter`, `SlotKind`, `Part`, `Section`, `sections`, `reporter_parts` and their helpers) is now `sections.rs`. The code moved as it was: only the two modules' headers and `pub(super)` on what the rest of the editor calls were added. No behaviour changed.
