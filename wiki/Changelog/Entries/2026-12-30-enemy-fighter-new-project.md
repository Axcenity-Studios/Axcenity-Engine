---
date: 2026-12-30
---
- **Enemy Fighter in a new project** (`editor` `app/enemy_fighter.rs`, `app/nothing_under.rs`; `gameplay` `combat_system.rs`): the game-jobs walk saw an inserted Enemy Fighter fall forever as Play started; it had been dragged to z -20.9, just past the edge of the Ground template's 40 by 40 ground (the editor's grid goes on past it). Play now warns, in the Output and a toast, of each character with no ground under it. The first Enemy Fighter offers "Let players fight too" (StarterPlayer `CharacterFighting`, one undo step), since a beginner never found the switch. A Fighter fires `KnockedOut(model)` when its blow takes the other's Health to 0 (a Damage Zone's knockout fires only `Died`), for the win message the layout thread adds. `docs/scripting/api-combat.md`.
