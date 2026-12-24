---
date: 2026-12-24
by: Claude
---
- **Hair lying on the head is no longer darkened by its data map's occlusion** (`render` `hair.wgsl` `hair_data_occlusion`): the occlusion in a hairstyle's data map (0.55 at the head, none 25 mm off it) now dims the sky's light only on loose cards, not on a shell or its strands. It took a short hairstyle 39% of its sky light, so its shaded side went from 29 to 17 of 255 outdoors once a project's character library was brought up to date. `docs/rendering/hair.md` "What it draws".
