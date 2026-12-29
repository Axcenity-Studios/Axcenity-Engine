---
date: 2026-12-29
---
- **Car ferry and ferry slip** (`procedural` `ferry.rs`, `ferry/*.rs`; `core` `class.rs`; `editor` Insert ▸ Ferry, Ferry Slip): a double-ended car ferry of our own design (car deck between tall casings, a lounge with seats on frames, tables, wheelchair spaces and lifts, a wheelhouse) that floats on the water under it, and a slip whose hinged ramp meets a ferry's car deck at the water's level, never steeper than 1 in 8. Built on the shared stainless fittings (`fittings.rs`). **Decision:** each is one generator with only Position and Orientation, its whole model one MeshPart, and neither collides yet; riding, a timetable and cars driving on come in their own changes. `docs/editor/ferries.md`.
