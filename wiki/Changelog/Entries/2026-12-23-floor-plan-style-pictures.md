---
date: 2026-12-23
---
- **The Style menu shows each style on your own building** (editor `app/style_pictures.rs`; Paul 2026-12-23): a card per style with a picture of the building being edited dressed in it (a sample house before there are walls), the style it has marked "In use". The pictures are drawn from a copy of the building's plans in a world of their own, made again by a fresh `Generators` in the style, by one offscreen renderer on its own thread, only while the menu is open, and again when a plan item changes. `docs/editor/floor-plans.md`.
