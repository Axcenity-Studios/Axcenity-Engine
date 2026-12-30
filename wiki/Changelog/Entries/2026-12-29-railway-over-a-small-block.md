---
date: 2026-12-29
---
- **A railway no longer rides over a small block under it** (`crates/procedural/src/paths.rs` `block_top`). A track drawn across the sample scenes' red Block climbed onto the block's top in a 0.35 m hump, which looked like the rails jogging sideways (it showed at extended and joined tracks drawn near the origin). A railway now lies on a block only where the block holds its whole bed; roads still lie on any block they cross. Tests cover single and double track, straight and curved, and the train's path.
