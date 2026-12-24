---
date: 2026-12-24
---
- **Stress scenes for a street of houses and riprap causeways** (`testing` `stress.rs` `Workload::Houses`, `Workload::Causeways`; `docs/benchmarks.md`). `axcenity-test --make-stress <folder> --workload houses` copies the floor-plans sample's house 10, 40 or 100 times down both sides of a street, and `--workload causeways` lays 1, 4 or 8 embankments 240 units long with riprap sides over flat terrain, as the road tests lay them. Both are made while the game runs (floor plan trims and roofs, road structures), so they measure models made at runtime and their far copies (#1401, #1405) on a PC. Test: `the_street_and_causeway_scenes_open_with_their_counts`.
