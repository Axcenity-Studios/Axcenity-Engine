---
date: 2026-12-29
pages: Engine-Systems/Rendering
by: Claude
---
- **New projects' exposure may brighten 4 stops** (`project/src/templates.rs`; the furnished test house at 1 pm, grey-blue in every room). A daylit room meters 5.6 to 6.3 stops under the key; with `ExposureDarkKeep` 0.5 it wanted 2.8 to 3.1 stops, and the class's `MaxExposure` of 2 held the kitchen and the bedroom at exactly 2. The templates now set 4: the kitchen's back wall goes from sRGB 49 to 91, and the house at 22:00, lit by its lamps, still takes 1.8 stops. `docs/rendering/post.md`.
