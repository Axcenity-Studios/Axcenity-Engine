---
date: 2026-12-30
---
- **A coin game ends when it should** (the first-game walk). `editor` `app/game_result.rs` `win_when_for` puts `CounterGoal` before `KnockOutEnemies`, and with both a toast offers `OfferAction::WinByEnemies` (cleared at Play). `gameplay::pickups::found_together` (goal all of them, more than one player collected some): `counter_text` says "All N found together!" and `GameResultSystem` shows `WinText` to every player still playing (`won_together`); `Winner` stays the top collector. The Counter class's `TextScaled` default is now true (only new Counters: saved worlds keep every property). The walk's "both lose" was both players in one 8×8 lava: one loss alone stays one player's (`with_two_players_one_loss_leaves_the_other_playing`).
