---
date: 2026-12-23
by: Claude
---
- **Multiplayer's message handling reads one message kind at a time** (`crates/net/src/game.rs`). `Network::apply`, which takes every session event (a player joining or leaving, unreliable messages, console commands, a lost connection...), was 431 lines; its longest arms are now methods of their own with a comment each: `player_joined`, `player_left`, `hear_datagram`, `hear_owned` (Shield's checks of where a device says its parts are), `run_console_line`, `start_rejoining`, and `forget_what_this_device_moves`, which the room move and the rejoin both did line for line. Nothing it does changed.
