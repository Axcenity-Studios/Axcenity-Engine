---
date: 2026-12-28
history: Floor plans: painted fences peel to wood
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Weathered fences** (building gap list item 9): painted picket and ranch fences are drawn as smooth Plastic paint, so a Weathering peeled them to plaster. A part's `UnderPaint` attribute (`core::weathering::UNDER_PAINT`, `Wood` or `Plaster`) now names what's under its paint whatever its Material (`Underlayer::named_on`, read by `scene` `aging::takes_of`), and the PlanFence generator sets it to `Wood` on every piece of a fence whose look is painted wood (`FenceLook::painted_wood`), so their paint flakes off grey boards. Over wood the paint now breaks into small angular flakes along and across the grain, with chips and islands near their edges, each board losing its own share (more near its ends and nails); the paint's edge stands proud through the normal with a thin dark step beside it, and the bare wood is silver grey to brown with grain lines, fibres and cracks, the finest detail fading with distance (`peeled_wood` in aging.wgsl; the scene gives each piece's grain and half length, `Aging::grain`, and its middle). Tests: `paint_peels_to_what_a_parts_under_paint_names`, `a_painted_wood_fences_paint_peels_to_wood_and_a_walls_does_not`, `paint_on_wood_peels_in_strips_along_its_grain`, `a_grains_way_is_coded_in_whole_degrees_either_way_along_it`. `docs/rendering/weathering.md`, `docs/editor/floor-plans.md`.
