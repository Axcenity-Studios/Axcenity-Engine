---
date: 2026-12-30
---
- **Transit: the Trains page shows the line with nothing selected** (`editor/src/app/transit_lines.rs` `rail_page_browsing`, `edited_line`; `roads.rs` `TrackJoin::touching`, `names`; `next_step.rs` `RoadEditing { track }`): a walk of Paul's two tracks end to end found that Transport > Trains with nothing picked showed no Transit panel, so the join offer was only found by clicking the track. Now the Trains and Metro pages show the first train line's card while nothing is selected; touching tracks are named ("This track touches Double Track2"); a selected railway's status line says track. A selected train seen from afar shows one lamp icon rather than a row over it (`viewport.rs` `one_icon_per_far_train`), each lamp's once the camera is close.
