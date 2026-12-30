---
date: 2026-12-30
---
- **Folding the Scene View's bars** (`editor` `scene_folds.rs`, Paul's request). The viewport bar, view cube, wind dial, ray tracing bar and every `scene_pill` get a fold button and fold to a round edge button (`scene_folds::tab`); the folded set lives in egui memory so `viewport.rs` and the app chrome share it without plumbing, and is saved as `folded scene bars`. `scene_pill` now returns `Option<R>` (None while folded). The ray tracing bar stays above a pill (`ray_badge::bottom` from `scene_folds::pill_rect`), which fixes the terrain bar covering it.
