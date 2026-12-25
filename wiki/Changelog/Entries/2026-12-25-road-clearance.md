---
date: 2026-12-25
---
- **Roads pass over roads with room under them** (`procedural` `road_shape::PASS_OVER`, `ShapeReason::Clearance { have, need }`; `editor` `viewport/road.rs` `Blocked::Clearance`): the shape check reads each road's height. Where two roads (or one road and itself, as a looping ramp) cross or overlap within 4 units of height they meet as before (crossing itself, running along inside, a shallow meeting); 6.4 m or more apart one passes over the other and nothing is a problem, a road running on top of another included; between the two the stretch is red with "Too close over or under a road" and how far apart they are.
