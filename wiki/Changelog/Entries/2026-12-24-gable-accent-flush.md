---
date: 2026-12-24
---
- **Gable accents tucked under the rake boards** (`procedural` `floor_plan/gable_accents.rs` `RAKE_FACE`, `SET_BACK`): a PlanRoof's `GableAccent` now has its front 0.02 behind the rake boards' face (0.15 out past the gable's edge), flush to the eye, with the rest of it back under the boards in the overhang, as a real one is fixed between the bargeboards. A test checks the front against the boards built and the two constants against the fascia profile. With its back on the edge instead, a deep ornament hung out in front of the boards, which was plain to see from the side on Paul's test house. `docs/editor/floor-plans.md`.
