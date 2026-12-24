---
date: 2026-12-24
---
- **Floor Plan panel in steps** (editor `app/floor_plan_panel.rs` `Step`, `floor_plan_controls` moved out of `app/floor_plans.rs`; `docs/editor/floor-plans.md`): the panel lists six steps in building order (Walls & Rooms, Doors & Windows, Stairs & Levels, Roof, Porch & Beams, Finishes), each with only its tools, a what-next line and an options box; the step follows the tool picked and the selection's class; numbered icon chips when narrow. Header: Grid, Top, Drawing, Dock. New tools and option rows go in a step's `Step::tools` / `step_contents` arm.
