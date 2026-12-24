---
date: 2026-12-24
by: Claude
---
- **Menu polish from Paul's review** (`editor` `app/chrome/menus.rs`, `layout/presets.rs`, `ribbon.rs`): Viewport no longer lists Light Cones and Game UI twice; the active View Mode and layout are ticked (`widgets::menu_choice`, `Layout::is_preset`) and Settings > Layout & ribbon outlines the layout in use; File's stylesheet rows have icons and a Styles section, with Check Assets and VS Code autocomplete under Tools; a ribbon group scrolled partly out of view keeps its caption under what shows, so Build's Measure has its label at 1920 px. `docs/editor/shell.md`.
