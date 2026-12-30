---
date: 2026-12-30
---
- **Play's character is read as the project opens** (`editor/src/app/play_warm_up.rs`): a thread puts the StarterCharacter (or the built-in character) together on a copy of the world and loads every model it's made of, as a dedicated server does as it starts (`load_starter_character_models`). Play's first frame read them on the frame thread: 2.4 to 2.8 s in a release build in the cloud in forest projects of 1,400 and 9,600 items, now 0.3 to 0.4 s. Pressing Play before the thread is done plays as before (`Assets` waits for a load under way rather than reading it again). `docs/architecture/play-mode.md`.
