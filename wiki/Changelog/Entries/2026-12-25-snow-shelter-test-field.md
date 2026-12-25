---
date: 2026-12-25
---
- **The snow-under-a-roof test uses a field the block is inside** (`render` `renderer/tests/weather.rs`): `snow_lifts_nothing_under_shelter_and_draws_no_skirt_in_clear_weather` gave its roof an 8-cell weather field. Since 2026-12-06 the near field fades into the far one over its outer 6 cells, so every cell of that field was edge: the block stood 45% in the open and took a 0.3-unit slab. The field is 16 cells across now, and the test passes again. The engine was right; a game's near field is 64 cells and comes with a far field that knows the roofs. Release known issue AX-0005.
