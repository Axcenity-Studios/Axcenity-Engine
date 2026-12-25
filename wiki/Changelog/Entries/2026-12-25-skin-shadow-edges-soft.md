---
date: 2026-12-25
---
- **A nose's shadow on skin is as soft as skin scatters light** (`render` `lighting.wgsl` `shadow_soft_least`, `skin.wgsl`, `ray_shadows.wgsl` `smoothed_along`): a skin pixel's shadow map filter and ray traced soft shadow blur reach at least 1.25 mm either way (`SKIN_SHADOW_SOFT_MM` 2.5 × `scatter`), so a nose's nearly hard shadow on the cheek no longer draws the nose's polygon outline as steps. The terminator wasn't the cause: a coarse sphere's own shadow ends where its shading does. Render tests in `renderer/tests/shadow_terminator.rs`. `docs/rendering/skin.md`.
