---
date: 2026-12-30
---
- **The measuring grid stays under roads seen low** (`render` `renderer/grid.rs`): the grid's depth bias kept a slope-scaled pull (`slope_scale: 2.0`) from before the camera's depth was reversed (ADR-0070), worth two pixels of depth, so seen low from about 25 units off it won over anything a few cm up on its surface (a road's asphalt stands 0.06 over its ground). It's 0 now; the constant pull and the editor's 0.002 lift keep the lines on their own surface. Test `seen_low_a_grid_shows_on_its_surface_but_not_over_a_road_lying_on_it`. `docs/editor/transforms.md`.
