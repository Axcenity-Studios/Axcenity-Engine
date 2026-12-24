---
date: 2026-12-24
by: Claude
---
- **Day and Night panel: the clock face's text uses the type scale** (`editor` `climate_inspector.rs`). Its time was written as 15 points and its sun or moon icon as 12, which `text_sizes_come_from_the_type_scale` refuses; they are now `type_scale::HEADING` (the same 15) and `size::ICON_SMALL` (13, a point larger).
