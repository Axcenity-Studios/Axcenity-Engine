---
date: 2026-12-25
---
- **Hand combat C1: strike paths and the fighter's rules** (`anim` `strike.rs` `StrikePath`, `swept_contact`; `gameplay` `combat.rs` `Fighter`, `resolve`): an attack's clip is baked once into where its striking capsules go and the window it can hit in (from `HitStart`/`HitEnd` events or the fastest outward move), with swept capsule contacts; a pure fighter times attacks, buffers presses into combos that chain only after the blow, holds hit stop, stuns, blocks and parries. Nothing plays it yet (stage C2). **Decision:** windows come from the motion unless the clip names them, so the CC0 starter clips work as they are. `docs/research/hand-combat.md`.
