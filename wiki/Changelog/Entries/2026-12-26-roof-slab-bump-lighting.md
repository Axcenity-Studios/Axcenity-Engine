---
date: 2026-12-26
---
- **No break in a roof's shingles beside a chimney** (`procedural` `lib.rs` `swept_model`): the roof slabs drawn as their own models (where slopes meet, and the pieces round a chimney's stack) carried no texture directions, so the covering's normal map was tipped one fixed way on them: where the courses run against +X it lit their edges the wrong way round, and beside a chimney, where such a slab meets plain wedge pieces, the shingles showed a straight break whose courses didn't seem to line up (the colour textures did line up: checked with a grid texture). Every swept floor plan piece drawn in a material file now gets its directions from its texture coordinates. Test: `a_slope_cut_round_a_stack_tips_its_shingles_bumps_the_way_its_courses_run`.
