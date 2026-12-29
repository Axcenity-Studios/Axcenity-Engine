---
date: 2026-12-25
history: Terrain notes the Scatter brush keeping plants and tree crowns out of buildings, and falling leaves stopping at walls
pages: Engine-Systems/Terrain
by: Claude
---
- **Plants keep out of buildings** (Paul's Overgrown Street room, 2026-12-25: a painted oak grew inside a house, two more pushed branches in through its walls). The Scatter brush's **Keep off parts** (on by default) leaves out spots where an item would stand in or grow into an anchored, colliding part, tested by the model's own size: stems low and narrow, the crown above at its full width, each an upright column against the part's box (`terrain/src/keep_out.rs` `KeepOut`, `PartBox`; procedural's `obstacles` now share its column test). Off, a stroke paints overgrowth into a ruin on purpose. **Clear plants from selection** takes the painted plants out of the selected buildings, one undo step. Scatter rules already kept out (`AvoidParts`). Falling leaves blown toward a wall higher than them drop down along it instead of passing in or jumping onto the roof (`scene/src/weather/leaves.rs`). `docs/editor/scatter.md`, `docs/rendering/seasons.md`.
