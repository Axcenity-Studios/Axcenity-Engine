---
date: 2026-12-31
---
- **A click on a street selects the road, not its Spline** (`editor` `app/splines.rs` `SplineAction::Edit`, `app/chrome/panes.rs`): in the second town block walk a click on a street selected its Spline, whose Properties show none of the road's settings, which hid every road setting from a beginner. The click now selects the road's TerrainPath, and its Properties show the road's settings first, then its line's own under **Its line**. The Explorer's Spline row still selects the Spline. `docs/architecture/splines.md`.
