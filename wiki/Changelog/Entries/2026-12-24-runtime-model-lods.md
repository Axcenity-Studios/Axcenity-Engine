---
date: 2026-12-24
---
- **Models made at runtime get simpler copies** (`assets` `Model::from_primitives_with_copies`; `procedural` floor plan trims and swept pieces, sketch solids, road pieces; `docs/rendering/models.md`): they were made with `Model::from_primitives`, which skips simplifying, so a street of detailed houses drew every trim, gutter and roof edge at full detail far away. They're now simplified as loaded models are (no clusters, no disk cache). A finish's relief stays drawn near only.
