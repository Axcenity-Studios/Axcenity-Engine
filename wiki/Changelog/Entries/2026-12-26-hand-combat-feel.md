---
date: 2026-12-26
---
- **Hand combat C4: how a fight feels** (`gameplay` `combat_feel.rs`; `anim` track `lower_body`; `character` `Controllers::jolt`): a fighter's attack and guard tracks ease `LowerBodyWeight` to 0 while its controller means to walk (its intent, not its speed, so a lunge keeps the clip's footwork), and light attacks move at 0.65. Each blow plays a thud by weight at the contact point (`core::sound::hits`; the takes come from a `Hits` Folder in SoundService, built-in ones reserved under `builtin:hits/`), the struck face takes `Pain` and the attacker's `Determined` (priority 5), and the first-person body camera gets a damped kick along the blow. **Decision:** no sparks for punches (realistic look); a stylised effect would be opt-in.
