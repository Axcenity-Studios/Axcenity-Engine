---
date: 2026-12-26
by: Claude
---
- **Fourteen garments taken out of the human base's wardrobe** (`assets/characters/human/wardrobe/`): V0rT3X's six arm sleeves and six stockings (Underwear 01) and Cortu's cargo pants and jean shorts (Pants 01). Each one's mesh says `license AGPL3` in the old MakeClothes exporter's header, while its clothes file and its pack say CC0, so the licence gate now refuses them like any other piece (the exception list is gone). Paul chose to take them out (2026-12-28). A saved character in the cargo pants or the jean shorts opens in the wool trousers or the faded jean shorts, and one in any of the stockings in the high socks (`manifests.STAND_INS`, the items' `replaces`; test `a_character_in_a_removed_garment_opens_in_its_stand_in`). One that wore sleeves opens without them, listed among its problems: no garment left is near enough. The Gloves slot stays, empty for now.
