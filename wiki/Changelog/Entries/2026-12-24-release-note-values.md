---
date: 2026-12-24
by: Claude
---
- **A release note the editor can't read no longer crashes it** (`crates/editor/src/version_explorer.rs`). Opening the Version Explorer, the start page or the project upgrade check panicked on main because four notes in `releases/unreleased/` said `subsystem = "rendering"` and one said `"procedural"`. Those now say `renderer` and `terrain`, and the editor leaves out and logs a file that doesn't load instead of stopping. Ten notes that named features missing from `releases/features/` now name an existing one (`editor.properties`, `editor.universal-search`, `editor.asset-browser`) or none, so `axcenity-release check` and the built-in history test pass again. `CLAUDE.md` and `releases/README.md` say to run that check before opening a pull request.
