---
date: 2026-12-23
by: Claude
---
- **Asset libraries from Git** (`editor` `asset_libraries.rs`, `app/asset_libraries.rs`; `repo` `Git::clone_latest`, `Git::update_latest`): Settings ▸ Asset libraries downloads a Git repository laid out like a project (newest commit only) into the editor's data folder, and the Assets panel lists its assets in a source of their own; using one copies it, with what it needs, into the project, as global assets do, so games and shared projects never need the library. Private GitHub repositories open with the editor's GitHub sign-in or the GitHub CLI's; addresses with a password in them are refused, so no token is saved. Models deeper than one folder under `assets/models` are their own files rather than an import's folder (`global_assets::own_files`, `packages`), and model properties take a model dropped from the Assets panel. `docs/editor/assets.md`.
