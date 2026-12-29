---
date: 2026-12-29
---
- **No bruise-like patch on the cheek beside the nose** (`assets/characters/human/refine.py`, `nose_refine.py` version 2): the nose step's division worked the skin's normals out again over the divided surface, and that surface has small waves between the kept corners (it is Loop's surface moved back onto them), so a light from the side drew mottled dark blotches on the cheek on every face, at rest too. With `keep_corners` the old corners now keep their own normals and each new corner takes the mean of its two. Only 1,368 of the body's rest normals change; every position and shape is as it was, and the engine's captures under the studio's side sun show the cheek smooth on both bodies.
