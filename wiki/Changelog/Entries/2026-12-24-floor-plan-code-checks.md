---
date: 2026-12-24
---
- **Code Checks for floor plans** (`editor` `app/clearances/code_checks.rs`): the Clearances overlay, now called Code Checks and switched from the Floor Plan panel's header too, also marks door swings over stairs or another door, rooms whose ceiling is under 7 ft over most of the floor or with a beam under 80 in, stairs whose risers or treads differ by more than ⅜ in, rooms with no door or opening, and bedrooms with no window or outside door. Stair walks now leave out the unseen ramp smooth stairs are walked on by, which had read as extra risers. **Decision:** design hints from IRC 2024 and the ADA, never a pass; ceilings measured by rays from what was built. `docs/editor/measure.md`.
