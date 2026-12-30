---
date: 2026-12-30
---
- **Health bar follows the player** (`gameplay::health::follow_local_player`, `unbound_bars`; editor `app/player_health_bar.rs`). A ProgressBar whose `Health` ObjectValue is empty is filled on each device from its own player's character Health, in a new CharacterSystem client step (the server's `bind_bars` handles bound ones). The first Damage Zone or Enemy Fighter inserted with no such bar in a Screen adds a `HealthHud` as a separate undo step (`EditorApp::insert` wraps `insert_one`), with an `OfferAction::UndoHealthBar` toast that undoes only while its step is last. New inserts only: saved projects are unchanged. The HUD now uses the game menu's 1280×720 layout and sits under the Menu button.
