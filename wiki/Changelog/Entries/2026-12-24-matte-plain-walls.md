---
date: 2026-12-24
by: Claude
---
- **Plain floor plan walls are matte** (`core` `class.rs` FloorPlan `WallMaterial` and PlanColumn `Material` default Plastic; `procedural` floor plan ceilings, trims, skylight curbs, `Finish::Plain`, the styles' plain walls; `scene` room paint; Paul 2026-12-23). They were SmoothPlastic (roughness 0.2), as glossy as polished plastic, so plain walls mirrored columns, window frames, the sunlit floor and the sky as ghost shapes. Plastic (0.5) took the ghosts away as well as 0.85 did in the PC diagnostic. A saved plan keeps the material it was saved with (the editor writes every property). Details: `docs/editor/floor-plans.md`.
