---
date: 2026-12-29
history: Animation: speaking mouths shut fully on M, B and P, round on "oo" and "w" with the corners closed, show the upper teeth on open vowels, and rest in pauses
pages: Engine-Systems/Animation
by: Claude
---
- **Speaking mouths move more like a real mouth** (`crates/anim/src/lip_sync.rs`, `crates/anim/faces/visemes/default.visemes.json`). Checked on frame strips and a clip of "We moved five boxes of food." with main beside it. Natural lip sync takes most of a neighbour's pout off an M, B or P (`Mouth_Pucker` parts the lips, which left a dark gap in the middle), and the default map presses them at 1.0. F and V lift the lower lip further (`Chin_Raise` 0.75, press 0.3), so no strip of lower teeth shows. "oo" and "w" hold their own `Mouth_Press`, a nearly shut jaw and unspread lips through their stretch, so the corners stay shut and only the middle opens as a small hole. The map's `jaw_share` rises from 0.4 to 0.6, so open vowels open by the jaw, and AI lifts the upper lip (0.6) and the lower one (`Chin_Raise` 0.7), showing the upper teeth more than the lower. A pause of 0.2 s or more rests the mouth until 0.12 s before the next sound; the lips had started rounding for a "w" half a second early. A true F (lower lip under the upper teeth) still waits for the face's `Lip_Roll_Lower`. [Animation](../../Engine-Systems/Animation.md)
