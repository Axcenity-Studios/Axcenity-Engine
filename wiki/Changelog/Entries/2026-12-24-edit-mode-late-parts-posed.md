---
date: 2026-12-24
by: Claude
---
- **Edit mode poses a part whose model comes in during posing** (`editor` `app/edit_characters.rs` `pose_at_rest`): whether any part is still loading is now taken before posing, not after, so a part that finished loading meanwhile (HairShort02, since reading its strands made it one of the last) is posed on the next frame instead of being left unposed. The round-trip test `parts_whose_models_load_after_the_body_are_placed_on_it` failed on main from this race.
