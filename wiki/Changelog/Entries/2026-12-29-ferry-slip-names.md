---
date: 2026-12-29
---
- **Ferry slips are named Slip 1, Slip 2** (`next_slip_name` and the Lies at / Sails to rows in `crates/editor/src/app/transit_ferry.rs`, the insert in `app/buildings.rs`). A ferry listed as "sails to FerrySlip" now reads "sails to Slip 2": a new slip takes the first number no slip has, and the ferry route's steps rename either slip in one undo step. `docs/editor/ferries.md`.
