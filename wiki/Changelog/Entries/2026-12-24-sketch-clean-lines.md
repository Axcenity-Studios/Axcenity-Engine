---
date: 2026-12-24
---
- **Sketch view, cleaner lines** (`render` `sketch.wgsl`, `debug_views.wgsl` `fs_capture`): no line among cut-out leaves, nor round twigs and branches inside the canopy, and no hole under seven pixels outlined, so trees are outlined against the sky or what's behind them instead of every leaf card; creases only between two real faces, so slivers (the side of road paint, far sidewalk joints, shingle steps) no longer leave hairy ticks; and a third pass (`fs_specks`) drops any line that doesn't run on six pixels, so the dotted rows along road paint far off and specks round small holes in a canopy are gone. A line that ends behind something nearer (a curb behind a trunk) no longer runs on across it. `docs/rendering/performance.md#sketch-view`.
