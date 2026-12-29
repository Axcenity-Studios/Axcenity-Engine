---
date: 2026-12-29
history: Roads: noise wall and road chain link from far away
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Noise wall and road chain link far off** (missing road assets, far view): a noise wall's stacked courses all took one part of `noise_wall_concrete`, so from 40 m every course showed the same streaks and smudges one over another. Each course in a bay now takes its own (`PanelFace`: two of five apart from a bay's start, every other one mirrored along the panel). The picture's broad mottling is fainter (0.03 to 0.01, its blotches 0.03 to 0.018), since each panel's piece of it ended in a hard step at the joints, and the damp band under each joint is broken into heavier and lighter stretches (`make.py noise_wall_concrete`). Along a road (`FenceLook::light`) a chain link fence's posts and top rail are now `Wire` solids (`Builder::pipe_solid`, no simpler copies or haze), so the renderer keeps them a pixel wide far off and fades them by the share they cover instead of letting them thin into broken dots. A road's Ranch (Board) fence now carries `UnderPaint` = `Wood` on its pieces, as a PlanFence's painted wood does, so a Weathering peels it to wood (`roadside_fences::painted_wood`, `lib::under_paint_wood`). Tests: `every_fence_style_builds_its_own_parts_with_posts_a_bay_apart` (courses differ), `a_road_chain_links_posts_and_top_rail_stay_a_pixel_wide_far_away`, `a_roadside_fence_runs_out_past_each_side_and_leaves_side_roads_open` (Ranch under paint). `docs/editor/floor-plans.md`, `docs/architecture/splines.md`.
