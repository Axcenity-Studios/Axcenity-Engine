---
date: 2026-12-23
history: Pipeline builds by memory: an Optimization Log entry
pages: Performance/Optimization-Log
by: Claude
---
- **Startup pipelines build one per GB of memory past 4 GB** (`render` `gpu::builds_at_once`, `in_parallel`, `AXCENITY_PIPELINE_BUILDS`; cinematic assets, found by the CA1b PC run; `docs/rendering/performance.md`): the first start after the shaders change builds the scene's eight big pipelines with nothing cached, and all at once took Desert Homestead from 3.1 to 8.6 GB on the PC (lavapipe 13.1 GB against 9.1 GB one at a time), enough to end the game on an 8 GB computer. Now all eight build at once from 12 GB, four at 8 GB, two when the memory can't be read; phones still build one at a time. `sysinfo` (already in the workspace) reads the memory.
