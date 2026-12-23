---
date: 2026-12-23
history: Changelog entries: one file per change in Changelog/Entries, folded into the history pages by `scripts/changelog.py fold`
pages: Changelog/Engineering-Changelog, Changelog/Documentation-History, Changelog/Entries/README
by: Claude
---
- **Changelog entries and translation changes, one file each** (new `scripts/changelog.py`, `wiki/Changelog/Entries/`; `locale` `build.rs` and `assets/locales/changes/`; `scripts/i18n/strings.py` `add`, `fold`; `scripts/check-wiki.py` checks the entries). Nearly every merge conflict between pull requests was two of them adding a line at the same spot in this page or Documentation history, and next the 11 translation catalogs. A pull request now adds its own entry file and its own translations file instead; the editor reads a translations file as part of each catalog, and one tidy pull request folds them in from time to time. **Decision:** shared pages and catalogs are written only by `fold`, in a pull request of its own; existing day pages stay as they are. `docs/development.md`, `docs/editor/translations.md`.
