---
date: 2026-12-23
history: Templates: the genre templates removed, the Arena a sample
pages: Architecture/System-Inventory
by: Claude
---
- **New Project offers Ground and Empty only; the Arena is a sample** (`project` `templates.rs`, new `from_sample.rs`: `create_project_from_sample`, `add_missing_game_character`; `crates/samples/projects/arena`; editor `start.rs`, `start/dialogs.rs`, `new_project.rs`, `app/session.rs`). First Person, Third Person, Vehicle, Top Down and VR Starter were deleted: few projects started from them, and each was one more game to keep working through every engine change. The Multiplayer Arena, the readiness acceptance game, moved to `crates/samples/projects/arena`, and its tests (server bots and character models, player hosted and menu join, editor two-client Play, `check-game-workflow.sh`) start from it. The sample leaves its players' default character (about 90 MB) out of Git and gets it when copied or opened. **Decision:** whole games to learn from are samples opened from Learn, not New Project templates; `--new-project --template arena` still works. `docs/project/templates.md`, `documentation/learn/make-a-multiplayer-game.md`.
