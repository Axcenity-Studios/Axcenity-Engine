---
date: 2026-12-25
---
- **Awnings and canopies over openings** (`procedural` `floor_plan/canopies.rs`; PlanOpening `Canopy`, `CanopyDepth`, `CanopySides`, `CanopyColor`, `CanopyStripeColor`): fabric (plain or striped, open or closed sides), standing-seam metal on tie rods, a bracketed door hood and a flat canopy on chains, from the building gap list (Paul 2026-12-25). Every piece is swept from a profile with `sweeps::swept`, so none needs a model file; the canopy's back stands on the wall's outside face over any cladding and relief (`cladding::outside_reach`). Properties only for now; a panel row waits for the heads and sills PR's Doors & Windows rows. `docs/editor/floor-plans.md`.
