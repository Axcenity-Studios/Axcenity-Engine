---
date: 2026-12-29
---
- **The editor starts on the Scene View alone** (`editor` `layout.rs` `default_dock`, `is_old_default`; `app/status_bar.rs` `console_chip`): Paul found the editor "an infinite switchboard". The starting layout is now the Scene View as the only tab in its place, with the Explorer above Properties on the right; Animation, UI Designer, Console, Assets, Profiler and Terrain no longer start open. The Console is a status bar chip that opens it under the Scene View. A saved layout that is still exactly the old starting layout loads as the new one; any layout someone arranged is kept. The ignored test `editor_overview` (`app/editor_overview.rs`) draws the editor at set moments and counts what can be clicked, to judge later layout changes. `docs/editor/shell.md`.
