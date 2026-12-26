# Vehicle cabin textures

The photographed maps of the built-in vehicles' cabins (Insert ▸ Vehicle, `crates/procedural/src/vehicles/place.rs`): seat cloth, the soft grain of the dashboard, door cards, steering wheel and hard trim, and the carpet. The editor embeds them (`crates/editor/src/app/vehicles.rs`) and writes them into a project's `assets/vehicles/<Name>/textures/` the first time that vehicle is inserted, beside its model files, which name them (`textures/`): a model's files must be in its own folder.

Every map is a light, even grey (averaging 0.62 in linear light): the model's material colour tints it, so one set serves a charcoal or a beige cabin. A model maps them in metres along the way each face faces, so a copy covers its real size (the table's last column).

Every set is from ambientCG, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from its 1K JPEG maps, with the architectural materials' helpers:

```
python3 -I assets/vehicles/textures/bake.py --fetch <empty download folder>
```

- `<name>_color.jpg`: the pattern in grey (sRGB), its broad light and dark patches taken out.
- `<name>_normal.jpg`: the OpenGL normal map (`NormalGL`); the grain's softened to 70%.
- `<name>_orm.jpg`: glTF's order, ambient occlusion in red, roughness in green and metalness (none) in blue, so a model file names it as both its occlusion and its metal-roughness texture.

| Files | Set | Authors | One copy |
|---|---|---|---|
| `seat_fabric_*` | Fabric 082 A (https://ambientcg.com/view?id=Fabric082A), ambientCG | Lennart Demes | 0.25 m on seats, 0.4 m on the headliner |
| `soft_grain_*` | Leather 026 (https://ambientcg.com/view?id=Leather026), ambientCG, its pattern at 30% | Lennart Demes | 0.35 m on soft trim, 0.2 m on hard trim |
| `car_carpet_*` | Carpet 016 (https://ambientcg.com/view?id=Carpet016), ambientCG | Lennart Demes | 0.6 m |

After changing a set, rerun `python3 scripts/asset-credits.py`.
