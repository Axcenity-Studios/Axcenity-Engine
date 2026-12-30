---
date: 2026-12-30
---
- **Title screens** (`TitleScreen` class, `gameplay/src/title_screen.rs` `TitleScreenSystem`, editor `app/title_screen.rs`). The game jobs walk found that a title with a Start button needed a script, and nothing kept the player safe before it. Each device shows its TitleScreen's Screen and hears Start (the Button's `Activated` connected from Rust, UI confirm or a controller's Start, as `step_input`); with `HoldPlayer` it holds input like dialogue, and the server keeps the waiting player's Health `Invulnerable`. `title_screen::start_over` is for the coming Play again.
