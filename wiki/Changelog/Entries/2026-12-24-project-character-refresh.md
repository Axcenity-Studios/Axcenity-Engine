---
date: 2026-12-24
by: Claude
---
- **A project's characters get the engine's newer hair, clothes and faces** (`project` `character_library.rs` `refresh_character_packages`, `editor` `loading.rs`): opening a project in the editor brings the shipped packages its character library holds up to date, replacing only files that are missing or still a version the engine shipped (`assets/characters/shipped-versions.txt`), keeping and naming edited or moved ones, renaming each file into place with the manifest last, and bringing in the pieces that replace a dropped outfit. A project copied before the strand files (Overgrown Street, 2026-11-26) gets them. Every file it replaces is copied first to `.axcenity/character-updates/<time>/`, and Output says so. The capture tool has a `play-close` view and `AXCENITY_CAPTURE_STRANDS_ALONE`. `docs/development/character-studio/architecture.md` section 15, `docs/rendering/hair.md`.
