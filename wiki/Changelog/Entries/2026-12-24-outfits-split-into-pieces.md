---
date: 2026-12-24
history: The wardrobe's twelve MakeHuman outfits are 18 pieces worn with anything; `replaces` in the item schema
pages: Engine-Systems/Characters, Roadmap/Known-Limitations
by: Claude
---
- **MakeHuman's outfits split into pieces you can wear with anything** (`assets/characters/human/split_outfits.py`, `avatar` `item.rs` `replaces`, `library.rs` `replace_items`, editor `panel/browser.rs` `outfit_chips`): the twelve system outfits were each one item in the top and bottom slots, so a shirt couldn't go with other trousers and putting on any top took the jeans off too (Paul, 2026-12-23: "these should be outfits"). Each is now cut into its pieces by its welded parts or texture islands (18 pieces: the masculine jeans and the blue T-shirt are shared), each keeping the outfit's weights and shapes with a cover map worked out again from the body (red, green and, for bottoms, the tucked-hem blue). An item's `replaces` names items the library no longer has, so a saved character in an old outfit opens and plays in its pieces. Twelve Outfits presets put the pieces back on together, from a new Outfits row on the Clothing page. The default game character wears the navy shirt and dark jeans. **Decision:** a set of pieces is a preset, never one item filling two slots. `docs/development/character-studio/architecture.md`.
