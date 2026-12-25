---
date: 2026-12-25
---
- **Sketch view papers** (`render` `sketch_style.rs`, `SketchStyle`, `Renderer::set_sketch_style`; editor `viewport/paper.rs`): the Sketch view draws on a choice of paper, Warm paper (now the default, softer than white), White, Grey, Blueprint (white lines on blue) and Dark (light lines on charcoal), or your own paper and line colors, from a swatch beside the Sketch button, saved between runs. The clay follows the paper and the lines keep a contrast of 4.5 or more on each. The measuring grid now shows in the Sketch view, in the paper's line color, and the handles get a dark edge there. Render Movie's As a sketch and `--paper` use it too. `docs/rendering/performance.md#sketch-view`.
