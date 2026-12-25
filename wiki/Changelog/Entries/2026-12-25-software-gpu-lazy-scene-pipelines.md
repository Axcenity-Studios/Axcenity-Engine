---
date: 2026-12-25
by: Claude
---
- **A software GPU builds the scene's pipelines when first drawn** (`render` `LazyPipeline`, `scene_pipelines`; `docs/rendering/performance.md`, the disk pipeline cache): the editor's render tests ran out of memory on the cloud's lavapipe. Each of the scene shader's 11 item and prefill pipelines kept 300 to 860 MB there, and a drawn one is compiled again when first drawn. A tree picture builds 2 of them now: its cold peak went from 12.9 GB to 10.0 GB and its time from 586 s to 405 s. Real GPUs build them all at the start, as before.
