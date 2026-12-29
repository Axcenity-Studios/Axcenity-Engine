---
date: 2026-12-29
---
- **Vaulting at a run** (`character/src/vault.rs`, `assets/characters/human/vault.py`): with `MantleHeight` on, a character running at a thin wall up to about hip high vaults it in one movement instead of stopping to climb up and walk across: it takes off before the wall, goes over with one hand on the top and lands running on the far side, in 0.64 s at the speed it ran. The default character's new `Vault` take is a speed vault, its legs kept inside the joint table and its knees on their hinges; HandPlacement puts its one hand on the real top. Walking, crouched, or at a wall too high or thick, it mantles as before. The course is in the prediction state and `Moved` (protocol 48). `docs/scripting/api-character.md`.
