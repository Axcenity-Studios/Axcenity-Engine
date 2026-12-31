---
date: 2026-12-31
---
- **New coins keep a unit of room** (the first-game rewalk: the first coin stood 0.3 units off the template's block and looked stuck to it). `spawning::COIN_ROOM` (1 unit) is the room `put_in_front_of_camera` asks `open_ground_beside` for round a coin; a Damage Zone keeps `BESIDE_ROOM` (2). Test: `new_pieces_of_play_stand_clear_of_each_other` checks the first coin is that far from the block.
