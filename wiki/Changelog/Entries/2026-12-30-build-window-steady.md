---
date: 2026-12-30
---
- **Build Game's window keeps one width** (the first-game walk: it grew ~17 pt a frame across the screen, and the Build click hit the Scene). In a window that fits its content (`ToolWindow::fit`), a field sized to `ui.available_width() - 90` widened the window each frame. `build_window_ui` now sets `ui.set_width(BUILD_WINDOW_WIDTH)` (520); test `the_build_window_keeps_its_width`.
