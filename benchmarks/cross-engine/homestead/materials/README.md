# Desert Homestead's material pass (D2, 2026-11-28)

A review of the scene's own materials, done after the engine's material work (D2's engine part: rough metals' lost light given back, glass keeping its reflections, `docs/rendering/stylized.md` and `models.md`). It is kept apart from the engine on purpose:

- **The project itself is not changed.** `refine.py <copy>` changes a copy, keeps the models it changes as they were (`materials-original/`, with SHA-256 sums) and lists what it changed (`materials-changes.json`). The cross-engine benchmark (`../run.py`) keeps drawing the original materials, so Axcenity, Unity and Unreal still draw the same scene.
- **Engine changes and material changes are shown apart:** stills of origin/main, of the engine changes with the original materials, and of both.

## What was reviewed

Every model's materials (`assets/models`, characters left out): their factors and their maps' means (base colour brightness in linear light, roughness, metalness), measured from the glb files, against what the real material measures. What was asked for, and what was found:

| Material | Found | Verdict |
|---|---|---|
| Truck paint (`Truck.glb` Body) | Roughness 0.81 ± 0.10 (paint about 0.6, rust 0.85), not metal | Oxidised old paint is that rough; a glossier coat would be a younger truck, a look to choose, not a fix. Left |
| Truck glass (`Truck.glb` Glass) | Roughness 0.35 | **Changed to 0.1.** Glass is 0.0 to 0.05; 0.35 blurred its reflection like frosted glass. 0.1 leaves it dusty |
| House windows (`House.glb` Glass) | Map 0.21 ± 0.14 | **Factor 0.5**, to about 0.1, as the truck's |
| Tyres (`Wheels`, `old_tyre`) | Roughness 0.83 to 0.87, not metal, base 0.05 (props) | Rubber. Left |
| Rust (`RustyMetal`, `RustyIron`, cans, rims, trash can) | Roughness 0.74 to 0.87, metalness 0 to 0.2 | Rust is an oxide, not a metal, and rough. Left |
| Porch wood (`TimberGrey`, `TimberBrown`, `DoorWood`, `PostWood`) | Roughness 0.74 to 0.84, base 0.26 to 0.36 | Weathered, sun-bleached wood. Left |
| Terrain (seven layers) | Poly Haven ARM maps (occlusion, roughness, metal), as scanned | Left |
| Vegetation (sage, brush, grass, juniper) | Leaves 0.7 to 0.85 rough, base 0.08 to 0.13 | Within dry foliage's range. Rabbitbrush's leaves are glossier (0.35 ± 0.33); their map says so. Left |
| House brass (`Lantern_01_brass`, `brass_pan_01` in `House.glb`) | Metalness map 1.0, metallic factor 0 | **Factor 1.** The house's copies had their metal zeroed; `props/Lantern.glb`, the same lantern, is metal |

Galvanised steel (`Galvanised`, `Zinc`) is drawn as a dull non-metal (metalness 0.01): weathered zinc's grey oxide layer is closer to that than bright zinc, so it was left; it is worth a look if the windmill should read as metal.

## What it changes

At 1920 × 1080, Ultra, MSAA 4× (the still tool, the same cameras): the truck's windows reflect the house and the sky sharply instead of as a blur (1.4% of the truck view's pixels change by more than 4 of 255, the mean by 0.27 darker, as a sharp reflection of the shaded wall replaces a blur of the sky); the porch view changes in 0.1% of its pixels (the windows); the hero view in 0.01%. Material factors cost nothing to draw.
