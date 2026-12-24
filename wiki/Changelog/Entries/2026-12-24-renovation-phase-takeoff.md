---
date: 2026-12-24
---
- **The quantity takeoff counts each renovation phase** (`core` `renovation.rs`, `procedural` `quantities.rs`, `quantities/export.rs`, editor `app/quantities.rs`): `Phase` and `phase_of` moved to core so the takeoff reads the same marks as the phase view. Every takeoff row carries its phase, `Quantities::phase_totals` adds up walls, openings, floor area, stairs and parts per phase, the Quantities panel's Summary shows them once anything is marked, CSV gets a "By renovation phase" table and JSON `phase` keys and `phaseTotals` (also in `FloorPlan:GetQuantities`). Tool comparison stage 6b. `docs/editor/measure.md`.
