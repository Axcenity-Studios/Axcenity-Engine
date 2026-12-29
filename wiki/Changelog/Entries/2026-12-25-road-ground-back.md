---
date: 2026-12-25
history: none
pages: none
by: Claude
---
- **Ground comes back when a road goes** (`procedural` `ground_back.rs`, `editor` `app/road_ground.rs`): deleting a road, or dragging its points elsewhere, lays the ground its Apply levelled back to a straight line between the land just past its reach on either side (eased over the last 2 units), and takes the road's paint off, in the same undo step. Ground another road still levels is kept, and roads near the old line are applied again. Paul chose this on 2026-12-25.
