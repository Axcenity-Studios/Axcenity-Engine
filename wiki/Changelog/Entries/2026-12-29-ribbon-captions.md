---
date: 2026-12-29
---
- **No ribbon caption repeats a button above it** (`editor` `ribbon_tabs.rs` `RibbonGroup::label`, `app/chrome/toolbar.rs`, `app/plugins.rs`; from the terrain thread's beginner pass): World's "Terrain" caption sat right under the Terrain button and did nothing when clicked. The groups are now captioned Landscape (not Land, which is "Terrain" in French), Trees & Plants and Add-ons. Test `no_ribbon_caption_repeats_a_button_above_it` draws every built-in page at 1920 wide and fails on a caption with a button of the same name above it. `docs/editor/shell.md`.
