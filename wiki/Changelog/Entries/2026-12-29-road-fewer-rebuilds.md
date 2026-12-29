---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **Roads build only what changed, off the frame** (`procedural/src/ground_near.rs`, `lib.rs` `RoadsSignature::hash_meeting`; `roads.rs` `Bend::lay`, `Crown::lay`, `chunks`, `cut_away_inside`; `paths.rs` `Bigger::out_of_reach`; editor `spline_content.rs`, `app/road_ghost.rs` `RoadGhostJob`): a road is made again only when a road that may meet it or the ground near it changes, each shared corner of a road's pieces is worked out once, a dragged road point moves only its outline until let go, and the Draw Road ghost is made on its own thread. Measured (Container, road builder alone, six crossing roads on a 513-sample terrain): the town 14.5 s to 4.3 s, one more road across it 21.0 s to 3.4 s, every piece bit for bit the same. `docs/architecture/splines.md`, The ghost.
