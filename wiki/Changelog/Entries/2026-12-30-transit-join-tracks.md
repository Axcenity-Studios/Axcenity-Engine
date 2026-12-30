---
date: 2026-12-30
---
- **Transit: two tracks end to end offer to join themselves** (`editor/src/app/roads.rs` `track_join_for`, `join_track_pair`; `viewport/segment_bar.rs` `join_tracks_button`; `properties.rs` `Edit::JoinTracks`): the layout thread's beginner joined two tracks only by drawing from one end to the other and never came across the Transit card's "Join into one track", the state Paul was in. With a railway selected whose end lies within 40 m of another's, straight on from it, "Join these two tracks" stands at the gap in the Scene View and in its Properties; one undo step, stations and trains kept.
