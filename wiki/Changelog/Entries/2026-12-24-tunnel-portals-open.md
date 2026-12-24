---
date: 2026-12-24
---
- **Tunnel portals stay open after Apply** (`procedural` `structures/tunnels.rs` `hole_mouths`): Apply cuts the approach to a tunnel down to the road and stops at a step up to the hill where the bore starts, and holes the cells there so the step doesn't close the opening. It only opened cells from half a cell before the bore's start, so when the step fell a little short of it (under the portal's face), its steep side was drawn across the opening (the engine check's portals both showed a wall of stretched ground). Cells out to the collar's front now open too where they climb more than half a unit over the road. Test `nothing_of_the_hill_stands_in_a_tunnels_portals_after_apply`. `docs/architecture/splines.md`, Apply.
