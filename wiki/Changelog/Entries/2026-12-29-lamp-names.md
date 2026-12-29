---
date: 2026-12-29
---
- **One name for each building lamp** (`editor` `app/building_lamps.rs`, `app/floor_plans.rs`, `app/wall_fixtures.rs`, `app/plan_tool_icons.rs`, `viewport/floor_plan.rs`): World ▸ Lights ▾, search, the toast, the floor plan's pill, the status line and a new lamp all say Ceiling Light (a new one is named so whatever its Kind; lamps named before keep theirs) or Wall Lantern (the pill's Wall Fixture button and the status line say the lamp picked, `wall_fixtures::tool_name`). A click that places one thing in a floor plan hides its snap guides until the pointer moves (`PlanInput::placed_at`), so no "In line" guide is left behind. `docs/editor/shell.md`, `docs/editor/floor-plans.md`.
