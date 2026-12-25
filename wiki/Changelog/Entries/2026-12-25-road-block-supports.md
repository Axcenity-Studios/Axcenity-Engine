---
date: 2026-12-25
---
- **Automatic roads off blocks stand on what's under them** (`procedural` `elevation::graded`, `structures::ground_reader`): between two Automatic points a road follows a straight grade from one point's height to the next, so one carried off a block's edge no longer dips down to the terrain first and floats back up; where the grade lies on a block's top it's on the block, with nothing under it and the terrain left alone. A bridge's deck starts at the block's edge, and its piers stand on a lower block they're over (or the terrain), not in the air or down through the block.
