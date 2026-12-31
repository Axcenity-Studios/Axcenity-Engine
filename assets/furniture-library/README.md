# Starter furniture

The furniture every project can place from Place ▸ Furniture, listed in the Assets panel as the Starter furniture library (`crates/editor/src/asset_libraries.rs` `starter_furniture`; `docs/editor/place.md`).

It's an asset library laid out like a project: models under `assets/models/furniture/<room>/`, prefabs under `assets/prefabs/furniture/<room>/` (the room folder, such as `kitchen`, is the section the Place panel lists them in). A piece is copied into a project, at the same paths, the first time it's used there. `packaging/stage.py` ships the `assets/` folder beside the editor.

Each piece is modelled for the engine, real size (1 unit = 0.35 m), its front at -Z, with CC0 textures at 512 px or less. `sources.json` gives each model's real size in metres and names the Poly Haven photo sets (CC0) baked into it; `scripts/asset-credits.py` credits them in NOTICE from it, and fails on a model it doesn't name (`docs/project/licensing.md`).

The pieces (16): Dining: DiningTable, DiningChair, Sideboard. Living room: Armchair, CoffeeTable. Kitchen: KitchenBaseCabinet90, KitchenSinkBase, KitchenWallCabinet90, KitchenRange, Refrigerator. Bathroom: BathroomVanity, Toilet, FreestandingBathtub, ShowerEnclosure. Lights: CagePendant, VanityLight. Doors, drawers, the oven door, the fridge doors, the toilet seat and lid and the shower doors are separate objects that open with a Mechanism; the lights carry their own Light.
