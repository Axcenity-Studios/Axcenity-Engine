---
date: 2026-12-29
---
- **A slide that ends crouched gets up into the crouch** (`gameplay` `humanoid.rs`, `SETTLE_AT`): with Crouch held as a slide from a run ends, the Humanoid plays `SlideEnd` for 0.2 s, as far as the take's crouch with the weight over the feet, then blends into `Crouch` over 0.15 s. Blending from lying straight into the crouch sat the body in the air halfway. The blends are short because `SlideEnd` goes on standing up under a blend (over 0.35 s the head rose 30 cm and came down again), and the one into `SlideEnd` is done before the crouch starts, since a blend started over drops the state it came from.
