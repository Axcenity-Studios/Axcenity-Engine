# `platform`

- Where the engine keeps files outside the game: the data, cache and temp folders (`data_folder`, `cache_folder`, `temp_folder`). Desktop answers come from the OS's environment; a host (Android, iOS, web) calls `set_host_folders` before anything asks. Behavior: `docs/architecture/portability.md` ("Folders").
- Files and clocks for every platform: `fs` (std's on desktop and phones, in memory in a web page, where `fs::memory::keep` reports a folder's changes for the page to store; `PathExt::fs_exists`/`fs_is_file`/`fs_is_dir`), `system_now`, `process_id`, `set_clock`. `streamed`: built-in files embedded elsewhere and fetched after the start in a page (`embedded!`, `arrive`, `generation`). Crates the player links use these, never `std::fs`, `Path::exists`, std's `Instant::now`/`SystemTime::now` or `process::id` (`docs/architecture/portability.md`, "Web"; checked by `scripts/check-targets.sh wasm32-unknown-unknown`).
- Standard library only, and no engine crate: `render` reads it, and `render` must not depend on `core`.
- Desktop paths must not change: `tests.rs` pins each one. A crate that needs a folder asks here instead of reading `APPDATA`, `HOME` or `XDG_*` itself.
