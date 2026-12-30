---
date: 2026-12-29
---
- **Plant drags keep where they were grabbed** (`editor` `viewport/plants.rs` `PlantDrag::from`, `app/plant_selection.rs` `drag_plants`): a walk of the plant jobs in the drawn editor found that a tree grabbed by its crown jumped on the first move so its foot sat under the mouse, several units behind where it was grabbed. The drag now moves the plants by how far the ground under the mouse has gone since the press. The walk itself is the ignored test `plant_walk` (`app/first_jobs_walk/plants.rs`). `docs/editor/selection.md`.
