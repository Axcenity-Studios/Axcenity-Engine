---
date: 2026-12-30
---
- **Players and enemies look different** (the first-game walk: three identical men in navy shirts). `avatar::looks::wear_plain_top` swaps the default navy shirt for MakeHuman's white T-shirt with a material `tint` (a tint multiplies, so only a white garment takes any colour). The editor dresses a new Enemy Fighter in red; `gameplay::player_looks::step_server` (from `step_health`) dresses each player after the first in `PLAYER_COLOURS` by rewriting the kept AvatarLook, which the description sync applies on every device; a `ToldApart` attribute marks a character done. `add_game_character_library` also copies the T-shirt into the project.
