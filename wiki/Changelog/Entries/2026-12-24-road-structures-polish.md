---
date: 2026-12-24
---
- **Road structures polish** (`procedural` `structures/`, Paul's review): Apply holes the terrain's cells in a tunnel's mouths (`structures::hole_portals`; roads read the ground under a hole as still there, `paths::solid_ground_y`), so the lit bore shows from the road; portals get a level headwall with a coping and a collar round the opening, and the floor and walkways run out to it. Suspension towers stand on footings and their cables go into anchorages on the ground past each end. A bridge's trusses share one height and bear on the abutment seats. Riprap gets loose stones from the debris generator (`RiprapStones`). `docs/architecture/splines.md`, Structures.
