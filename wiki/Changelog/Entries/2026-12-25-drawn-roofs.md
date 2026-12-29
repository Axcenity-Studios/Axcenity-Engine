---
date: 2026-12-25
---
- **Floor plans: draw a roof by hand** (`procedural` `floor_plan/drawn_roofs.rs`, `editor` `viewport/floor_plan/roof_draw.rs`, `app/plan_drawn_roofs.rs`): a PlanRoof's new `Outline` is an outline of its own, any shape, covered in place of the walls' or its rooms'. The Roof step's **Draw Roof** tool picks a roof type from pictures, then a drag draws a rectangle or clicks draw corner after corner, snapping as walls do and to other drawn roofs, with the roof's ridges and hips shown as it's drawn; **Draw It By Hand** turns the automatic roof into drawn ones. `docs/editor/floor-plans.md`.
