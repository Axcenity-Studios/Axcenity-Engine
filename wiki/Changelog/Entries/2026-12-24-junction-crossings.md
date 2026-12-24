---
date: 2026-12-24
history: Splines and procedural: crossings on both roads, angled mouths
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Junction crossings and angled mouths** (`procedural` `junctions.rs`, `roads.rs`; from Paul's review of the junction pictures): a bigger road with `Crosswalks` now gives way too, so two Streets meeting get a zebra crossing and stop line on every leg and no centre line across the junction. A street coming out at an angle pulls its stop line and crossing back until both its edges are clear of the bigger road, and a sharp corner's arc is smaller (its straight edges at most 1.25 radii), so both sides round off evenly. A solid line left as a stub under 8 units between two junctions isn't painted. `docs/architecture/splines.md`, Where roads meet.
