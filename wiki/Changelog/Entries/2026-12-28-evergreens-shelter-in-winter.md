---
date: 2026-12-28
by: Claude
---

- **Evergreens keep sheltering in winter** (physics `Plant::keeps_leaves`, `KEEPS_LEAVES_MARK`; scene `cast_columns`, `crowns_leafy`; render `climate_uniform`): each crown a weather ray lands on says whether its tree keeps its leaves, and the field thins only the others as the Season leaves them bare (`BARE_CROWN_KEEPS`). Before, the Season thinned the snow under every crown on the GPU, a pine's too, while rain and the shade under bare oaks stayed leafy; now all three read the field's canopy.
