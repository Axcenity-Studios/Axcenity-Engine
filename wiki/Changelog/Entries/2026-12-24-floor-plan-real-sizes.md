---
date: 2026-12-24
---
- **New floor plan doors and stairs at real-world sizes** (`procedural` `floor_plan/openings.rs` `DOOR`, `editor` `app/floor_plans.rs` `NEW_STAIR`): door presets make a 36 × 80 in leaf (2.95 × 6.0 units) instead of 4 × 7.5 (1.4 × 2.6 m), pairs, sliders and garage doors to match; the Stairs tool's new stairs rise no more than 7¾ in a step, with a 1.1 in nosing and a 36 in handrail. **Decision:** only newly placed pieces change: class defaults stay, so saved buildings and script-made pieces keep their sizes. `docs/editor/floor-plans.md`.
