# `platform`

- Where the engine keeps files outside the game: the data, cache and temp folders (`data_folder`, `cache_folder`, `temp_folder`). Desktop answers come from the OS's environment; a host (Android, iOS) calls `set_host_folders` before anything asks. Behavior: `docs/architecture/portability.md` ("Folders").
- Standard library only, and no engine crate: `render` reads it, and `render` must not depend on `core`.
- Desktop paths must not change: `tests.rs` pins each one. A crate that needs a folder asks here instead of reading `APPDATA`, `HOME` or `XDG_*` itself.
