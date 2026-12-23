---
date: 2026-12-23
by: Claude
---
- **Eave brackets and gable peak ornaments from model files** (new `procedural` `floor_plan/brackets.rs`, `floor_plan/gable_accents.rs`; `roof_edges.rs`, `roof_creases.rs` `gable_peaks`; PlanRoof `Brackets`, `BracketSpacing`, `BracketHeight`, `GableAccent`, `GableAccentWidth`; editor Properties model picker `model_control`, `Edit::PickModel`). A roof hangs a chosen corbel or bracket model under its eaves, evenly spaced, and an ornament at each gable's peak that follows the roof's pitch when the model splits into `Accent` (drawn at 45°) and `Finial`. Missing files make nothing, so the engine needs no models of its own. `docs/editor/floor-plans.md`.
