---
date: 2026-12-24
history: Crates table back in step with the manifests
pages: Architecture/System-Dependencies
by: Claude
---
- **Crates table in step** (`docs/architecture/crates.md`): `scripts/check-crates.py` found 46 errors on main. 43 were the table falling behind the manifests: rows for `cloud`, `player-mobile`, `player-web` and `shield` were missing, `platform` (files and clocks since the web player groundwork) was missing from 22 rows, and `editor`, `server`, `net`, `sim`, `scene`, `gameplay`, `procedural` and five editor crates (`locale`) used crates their rows didn't name. The table now matches; the three rule errors left (`terrain` and `avatar` reaching `platform`, `avatar` reaching `render-types` through `assets`) wait on a decision about the rules. [System Dependencies](../../Architecture/System-Dependencies.md) says why most crates now use `platform`.
