---
date: 2026-12-30
---
- **Pieces of play stand on their own** (the first-game walk: lava inside the selected enemy, a coin half in a block, the enemy in the row of coins). `Insertable::stands_alone` (Character, EnemyFighter, SpawnLocation, DamageZone, Coin, Checkpoint) skips a selected Model in `tree::insert_parent` (a Folder still takes them; `places::PLAY` keeps the Model row's Insert menu in step), and no part goes into a Model with a Humanoid. `spawning::open_ground_for` also refuses a spot with any findable part (CanQuery on) up to `CLEAR` (3) units above the ground, and coins are placed like Damage Zones. Tests in `app/landing_tests.rs`.
