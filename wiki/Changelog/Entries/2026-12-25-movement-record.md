---
date: 2026-12-25
---
- **Shared movement record, requests and interrupts** (`core` `locomotion.rs`, `character` `moves.rs`, `gameplay` `humanoid.rs`): each controller step records a `MoveFrame` (kind, phase, time, velocity, the ledge the hands hold, kept for the whole hold) for combat and animation's post-pass to read instead of the controller's internals; the Humanoid copies it into `AnimatorState::movement`. Combat changes movement only through `Controllers::set_request` (speed scale, turn limit, a lunge `Warp`) and `Controllers::interrupt` (Stagger/Down with a knockback). First step of Paul's 2026-12-25 movement brief, the seam the combat and surroundings threads build on. `docs/scripting/api-character.md`.
