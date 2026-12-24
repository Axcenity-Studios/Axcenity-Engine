---
date: 2026-12-24
---
- **Model materials draw a height map as parallax depth** (`assets` `ModelMaterial::height_texture`/`parallax_depth`, `PARALLAX_DEPTH` 0.05; `scene` passes `TextureMaps::height`; cinematic assets CA2, PR 2; `docs/rendering/models.md` "Maps beside the model"): a scanned asset's displacement map beside it, or an FBX texture whose name says displacement or height, is drawn with the existing item parallax (not with an opacity map, whose shader slot it takes). Bump maps stay left out (`MapLeftOut::Bump`). Cooked models keep it; the Import dialog has a Height row that becomes the SurfaceAppearance's `HeightMap` and `ParallaxDepth`.
