---
date: 2026-12-29
history: none
pages: none
by: Claude
---
- **Ground kept under roads** (`core/src/kept_ground.rs`, `procedural::ground_back::keep_what_was` and `lay_back`): every road's Apply keeps what each sample it changed was before, and the painted plants and trees it cleared; deleting or moving the road puts them back exactly, edits made since kept. Saved as `roads-ground.bin` and `roads-foliage.json` in the terrain's folder. `docs/architecture/splines.md`, Point editing; `crates/terrain/src/files.rs`.
