---
date: 2026-12-24
by: Claude
---
- **The polo shirt's new version is in the shipped character versions list** (`assets/characters/shipped-versions.txt`). #1363 changed `PoloTShirt.glb` without rerunning `shipped_versions.py`, so a project holding that new copy would have counted it as the person's own edit and never had it refreshed again. The list is regenerated, and the test that checks it now says why it matters and which script to run.
