---
date: 2026-12-29
---
- **A parked Airliner in the editor** (`crates/procedural/src/air/placed.rs`, `air/solid.rs`, `air/airliner_stairs.rs`; editor Transport ▸ Planes). The airliner is now a generator class placed on the ground where the camera looks, side on with its doors toward the camera. It collides as its own convex pieces (body stretches, wing slabs, engines, gear), so people walk under its wings. Boarding stairs (`Stairs`, on by default) climb to its front door in steps of at most 0.19 m, and a `FrontDoor` Attachment marks the door for a jet bridge later. Its tile says it's parked: it can't be flown yet. See `docs/editor/planes.md`.
