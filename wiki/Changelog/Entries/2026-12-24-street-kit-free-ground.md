---
date: 2026-12-24
---
- **Street kit inserts land on free ground** (`editor` `app/street_kit.rs`): a piece inserted with nothing selected used to stand wherever the view looked, even right against a piece already there. In the PC hand test, a parking lot light landed 0.9 m in front of a wooden pole, its arm against the pole's crossarm. Now it steps sideways across the view onto the nearest free ground at the same level, keeping about 1 m (`CLEARANCE`) from other StreetFixtures and solid parts. The ray that finds the ground under a piece passes through street pieces, so a new pole never stands on another one's top.
