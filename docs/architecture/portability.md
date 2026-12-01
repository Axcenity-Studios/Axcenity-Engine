# Portability

Which platforms the engine targets, and how file access stays portable.

Desktop comes first, with Windows and Linux as the primary platforms. macOS still builds and ships in releases, but it's secondary: a change doesn't have to be verified there. Mobile and web aren't immediate priorities ([development policy](../development-policy.md#platforms)), so don't give up a desktop capability for them, but avoid platform-specific dependencies where practical. All runtime file access goes through the asset system (the `assets` crate, since Phase 17), never direct `std::fs` calls in gameplay code, so web and mobile stay possible later. The one exception is save slots, which the `save` crate reads and writes in the player's data folder (`save::game_folder`, per OS; see `docs/architecture/saves.md`).

## The player as a library

`crates/player` is a library with one entry point, `axcenity_player::run(Launch)`, and a thin desktop program (`main.rs`) that calls it with the process's command line (AXP1-C). `Launch` holds the command line, the game when the host knows it (`Game::Folder`, `Game::File`, or `Game::Bytes`, a packed game's bytes, for Android and iOS hosts reading it from the app's package) and the event loop to run on (Android's host builds it from its activity). Flags, logs and exit codes are the same as the program's always were. A packed game, from a file or from bytes, is unpacked into the temp folder and removed when the player exits.
