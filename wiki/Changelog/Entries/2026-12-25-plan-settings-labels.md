---
date: 2026-12-25
by: Claude
---
- **Five building and road settings get a place in Properties, and the road kinds panel takes its sizes from the type scale** (`editor` `properties/labels.rs`): a floor plan's Frame material file and a door's Door material file (Advanced), a stair's and a ramp's Railing style, a railing's Style, and a traffic signal's Street name sign had no section and showed under Other with their code names; `building_settings_have_their_own_sections_and_plain_names` failed on main; the Road kinds panel's add tile and icon choices used font sizes written as numbers (`text_sizes_come_from_the_type_scale` failed on main) and now use `type_scale::DISPLAY` and `size::ICON_LARGE`.
