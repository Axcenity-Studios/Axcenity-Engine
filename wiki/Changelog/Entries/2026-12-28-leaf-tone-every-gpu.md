---
date: 2026-12-28
by: Claude
---

- **Leaf tones the same on every GPU** (`shader.wgsl` `plant_random`, `leaf_tone`, `seasoned_leaf`): each plant's tone, hue and autumn colour come from an integer hash of where it stands instead of `fract(sin(x) * 43758.5453)`, whose last bits differ between GPUs, so the same tree no longer looks a fifth brighter on one machine than another. A toned leaf's colour is held to white. The render test `a_leaf_gives_back_no_more_light_than_reaches_it` asks "light comes through" of a leaf that takes some light (a white leaf gives all of it back either way); it failed on Paul's PC only.
