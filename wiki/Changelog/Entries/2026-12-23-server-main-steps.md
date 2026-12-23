---
date: 2026-12-23
by: Claude
---
- **The dedicated server's start-up reads as named steps** (`crates/server/src/main.rs`). `main` was one 675-line function; it is now 239 lines that call `unpack_game_file`, `load_levels`, `http_allowlist`, `hub_link`, `set_up_shield`, `check_game_content`, `load_bans`, `set_network_options`, `serve_rooms`, `host_one_world`, `Services` (console, RCON, health check, heartbeat), `finish_bench` and `rest_until_next_frame`, each with a comment saying what it does. Nothing it does changed: the same steps run in the same order with the same messages, and the guards that must live as long as the server (the unpacked game, the save lock, the hub listener) stay in `main`.
