---
date: 2026-12-29
history: Terrain development guidance: chunk versions come from one shared count
pages: Engine-Systems/Terrain
by: Claude
---
- **No more strips of sky through a new landscape** (`core` `terrain.rs` `next_version`, scene `terrain.rs`): Paul saw a long straight strip where the sky showed through the forest floor after generating. The renderer keeps each terrain chunk's mesh by terrain, place, level and sides and uploads it again only for a new version, and every `TerrainData` counted its chunk versions on from its own newest one, so two landscapes made the same way (each Generate preview, or Generate again after an undo) had the same versions and the renderer went on drawing chunks of the one before among the new one's, with gaps where their heights didn't meet. The versions now come from one count shared by every terrain, so a version names one ground everywhere. Tests: core `a_chunk_version_is_never_shared_by_two_different_grounds`, scene `a_new_landscape_made_the_same_way_never_draws_under_the_last_ones_versions` (fails on the old count). `docs/terrain.md`.
