---
date: 2026-12-31
---
- **A house resizes as one** (`editor` `app/house_resize.rs` `with_other_floors`, `kept_in_place`; `PlanInput::every_floor`): from the beginner house walk, widening a two-storey house moved one floor's wall only, and the doors and windows on the front wall slid with the moved corner because their `Offset` is measured from the wall's Start. Now an outside wall dragged whole moves on every floor where a wall lines up with it, and openings, fixtures and bays on stretched walls keep their place; a panel box changes one floor alone. `docs/editor/floor-plans.md`.
