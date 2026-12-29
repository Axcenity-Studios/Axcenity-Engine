---
date: 2026-12-25
history: Floor plan stairs get styles (Residential, Industrial, Concrete, Stone, Modern, Deck) and a choice of what's under them, shared with ramps
pages: Architecture/Splines-and-Procedural
by: Claude
---
- **Stair styles and undersides** (`procedural` `floor_plan/stair_styles.rs`, `floor_plan/undersides.rs`; editor `app/stair_styles.rs`, `app/stair_pictures.rs`): PlanStair `Style` (`PlanStairStyle`: Basic default, Residential, Industrial, Concrete, Stone, Modern, Deck) builds treads, risers and sides the way each is really built, with `RiserColor`/`RiserMaterialVariant` and `SideColor`/`SideMaterialVariant` beside the treads' Material, Color and MaterialVariant; `Underside` (`PlanUnderside`: Solid, Supports, Open, Custom) on PlanStair and PlanRamp, one shared builder. A PlanColumn at Height 0 now reaches up under stairs and ramps too (`undersides::over` in `Column::top`). **Decision:** old projects keep their look byte for byte (Basic, and Solid off reads as Supports with the old stringers); a style picked in the panel sets materials, colours, nosing and RailingStyle in one undo step, while a script setting Style changes only the build. `docs/editor/floor-plans.md`.
