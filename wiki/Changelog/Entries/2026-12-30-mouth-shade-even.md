---
date: 2026-12-30
---
- **Back teeth fade evenly** (`crates/render/src/shader.wgsl`, `assets/characters/human/teeth.py` version 11): deep in a mouth the sun's and lamps' light now takes all of the mouth shade, as the ambient light does, with no micro-shadowing on top (it took 85 %, plus a squared fall-off at a slant). In a laugh the back teeth kept a fifth of the sun where their ambient light kept a sixteenth, so each cusp read lit or black: speckled grey lumps. The teeth now darken gradually along the arch, to 0.35 of the light at 30 mm behind the front teeth (0.06 at 14 mm), so the back teeth stay tooth-coloured beside the canines.
