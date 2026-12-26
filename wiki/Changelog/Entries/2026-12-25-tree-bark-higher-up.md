---
date: 2026-12-25
history: Specialized editors (Tree Studio) gains bark of another look higher up, species reshaped after references, White Pine and Blue Spruce
pages: Editor/Specialized-Editors
by: Claude
---
- **Bark can change part way up a tree** (`procedural` `tree/recipe.rs` `UpperBark`, `tree/mesher.rs` `split_upper`, `tree/mod.rs`): a recipe's `Bark::upper` gives the bark above a share of the tree's height its own maps and colour, along a ragged line round the trunk, as its own `UpperBark` material. The Pine is dark grey-brown and plated low and orange above, after Paul's Scots pine reference, and the Birch white above a dark, fissured foot; the Oak and Willow bark is tinted browner (the oak scan read blue-grey under the sky) and the Spruce's greyer. The Pine is also a Scots pine in shape: a crooked, open umbrella of needle clumps on a few big limbs instead of flat even tiers (generator version 18). Birch, Willow, Poplar and Spruce are reshaped after Paul's sheets, and two species are new (`Preset::WhitePine`, the old tiered pine with a straight leader and blue-green needles; `Preset::BlueSpruce`, a broader, stiffer, silver-blue spruce; `Preset::Boxwood`, a dense round shrub; `Preset::Juniper`, a low spreading shrub; `Preset::PineSapling`, a young pine in whorls). The Bush fans out in many stems from the ground.
