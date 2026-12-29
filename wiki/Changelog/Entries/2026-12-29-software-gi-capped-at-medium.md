---
date: 2026-12-29
---
- **Software GI capped at Medium** (`render-types` `SOFTWARE_GI_CAP`, `GraphicsSettings::software_gi_full_quality`; editor `software_gi_cap`): ray traced GI traced in software (no ray queries, or Hardware ray tracing off) is traced at Medium at most unless Full quality is ticked beside Global illumination. On Paul's forest at 1080p (RX 9070 XT) the GI pass took 5.9 ms at High against 3.4 at Medium with no visible difference, so the player went from 47 to 54 fps. The Global illumination cost tag now gives each level's cost in software. `docs/rendering/ray-tracing.md`, `docs/rendering/settings.md`.
