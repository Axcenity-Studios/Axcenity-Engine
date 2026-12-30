---
date: 2026-12-30
---
- **Hung pieces line up with the one beside them** (`editor` `app/back_to_wall.rs` `line_up`, called by `hang_on_wall`, so drops and the Place panel's ghost both use it). Found in the kitchen walk: each wall cabinet hung at the pointer's height, and four heights had to be typed. A hung piece now matches its top or bottom (the nearer) to the piece on the same wall beside it, when that's within 1 unit along the wall and 0.6 units in height. It never moves down into what's under it. Pieces at least 0.7 units deep (cabinets) also butt up against each other; pictures keep their gap. `docs/editor/assets.md`.
