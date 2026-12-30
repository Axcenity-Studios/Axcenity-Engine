---
date: 2026-12-30
---
- **A road click too close to the last point, and Enter on one point, say why** (`editor` `viewport/road.rs` `Blocked::TooShort`, `RoadAction::OnePoint`): the editor walk drew a Street along the roads sample's road from the default camera; the two clicks landed under 5 units apart, less than half a Street's width, so the second was dropped silently and Enter on one point did nothing. The short click is now refused with its reason in the status line (a double-click still finishes), and Enter or a double-click on one point says the road needs a second point and keeps the first. `docs/architecture/splines.md`.
