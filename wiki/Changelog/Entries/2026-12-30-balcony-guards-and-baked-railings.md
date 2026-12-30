---
date: 2026-12-30
history: Floor plans: one set of balcony guards; baked railings still stop people
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Balconies and railing guards together** (PRs 1997 and 2016 met on main): a balcony laid its own unseen guards and the railing kit laid its `RailGuard`s too, two walls a side. A balcony now keeps the kit's, and lays its own (`balconies::guards`) only for a glass railing, which it builds itself. Bake as Meshes failed on a house with railings ("Nothing of the parts can be seen"): the guards, alike in every merged property, made a mesh of their own with nothing to draw. They now stay parts (`bake_meshes::batches_of`, the `StopsCharacters` attribute), so a baked railing still stops characters and lets shots through. Tests: `a_balcony_takes_the_railing_style_asked_for`, `bake_meshes_tests::a_baked_houses_railing_guards_stay_parts_that_stop_characters`. `docs/editor/floor-plans.md`.
