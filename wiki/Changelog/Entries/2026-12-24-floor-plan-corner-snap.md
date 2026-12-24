---
date: 2026-12-24
by: Claude
---
- **Floor plans: a wall ending nearly on a corner joins it** (Paul's 2026-12-23 hand test, the gap at a corner of his white building; editor `viewport/floor_plan.rs` `snap_corner`, `near_corner`). A corner only snapped within 10 points of the mouse, and a 15° turn with its length on the grid could carry a long wall's end a wall's thickness past the corner the mouse was on, so the two walls stopped short and left a notch. For the Wall and Room tools and a dragged corner, a point closer to a corner than a wall's thickness (snapped, or under the mouse) now goes onto it.
