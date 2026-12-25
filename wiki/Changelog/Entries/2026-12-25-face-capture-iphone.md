---
date: 2026-12-25
history: Face capture reads an iPhone's depth camera through Live Link Face (stage C4)
pages: Architecture/System-Inventory
by: Claude
---
- **iPhone depth camera** (`facecap`, `editor`): the Mocap view's Face camera gains an iPhone source that listens for Epic's Live Link Face app on UDP port 11111 (`facecap::live_link`: the packet, a receiver keeping the newest frame, and ARKit's 52 weights onto the engine's controls from the performer's resting face). Depth takes are `.facetake` format 2 (the 61 numbers per frame), clipped like the webcam's. **Decision (Paul):** Live Link Face rather than a paid app; its in-app licence is to be read on the phone before games rely on it. Head-turn units and signs are unconfirmed until a phone is tried (C5). `docs/research/face-capture.md`.
