---
date: 2026-12-30
---
- **Transit: a picked train has its own card** (`editor/src/app/transit_train_card.rs`: `line_train_of`, `train_now`, `next_stop`, `set_line_cars`, `remove_line_train`, `ride_line_train`; `transit_land.rs` `trains_edits_for`): a line's train picked showed only Streaming, Pivot, Attributes and Tags. Its card now says which line it runs on and where it goes next, and changes the line's cars and top speed (every train of a line shares them), rides it, or runs one train fewer.
