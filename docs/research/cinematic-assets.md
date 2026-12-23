# Cinematic assets without LOD work (2026-12-23)

Paul's ask (2026-12-23): drop full cinematic assets such as Quixel Megascans into a game or showcase without worrying about lag or levels of detail, with lighting like Lumen's. This page says what stands between the engine on main (7d66f8b41) and that goal, and the order the gaps are closed in. It follows the virtualized geometry work ([../rendering/virtual-geometry.md](../rendering/virtual-geometry.md)).

## The licence

Megascans are on Fab under the Fab Standard License. It allows use "with any compatible tools (usage is not limited to Unreal Engine)", in commercial projects, and sharing with collaborators on the same project, including through a private repository. It forbids redistributing the assets on their own ([Fab licence summary](https://www.fab.com/cla); since November 2026 the whole Megascans library is free again on Fab). So:

- A game or showcase made with Axcenity may use them, and a built game may ship them inside it.
- They must never go into this repository, its samples, tests or fixtures, which are public: test with them in `local/` or the projects folder outside the repo only. The fixtures below are generated.

## Where the engine stands

| Need | Today | Gap |
|---|---|---|
| Meshes of any density without LOD work | Every mesh gets levels of detail at load (simplified, or cuts of its clusters). Opaque, still or swaying meshes of 16,384 triangles or more draw as clusters: 1,600 copies of a 250,000-triangle rock went from 95 to 425 fps on the owner's desktop. Pages of coarse clusters keep far meshes small | Cut-out meshes (`AlphaMode::Mask`: scanned plants, leaves, fences) and skinned meshes keep the plain levels. A cut-out plant of a million triangles is simplified, not cut per view |
| Textures at 4K and 8K | Cooked to BC7/BC5 with every mip level, held whole in memory and uploaded whole; past the texture memory budget the least recently drawn lose their largest levels | Nothing loads only the levels a view needs. A 8K BC7 texture is 85 MB with its levels, and a Megascans asset has four to six maps: a scene of 40 such assets wants 15 to 20 GB before the budget starts cutting, all of it read from disk and held in RAM. The Nov 2026 branch `vram/texture-need` (GPU levels by need) measured nothing in Desert Homestead, whose textures are all needed; 8K sets are its case |
| Import with no setup | glTF, FBX, OBJ and USD import; map roles are guessed from file names (`model/maps.rs`), packed maps (ORM and others) are read; FBX in centimetres comes in at real size with Real size on | A model whose material names no maps (common in scanned-asset FBX exports, which ship the maps loose beside it) gets none: loose maps aren't matched to it. Displacement (height) maps on models are dropped (`Role::Height`), though SurfaceAppearance and terrain draw parallax from one. Translucency maps (plants) aren't read. Separate `_LOD0`…`_LOD5` files of one asset come in as separate models |
| Lighting like Lumen | Probe GI relit on the GPU, screen-space GI at High and Ultra, ray traced shadows, AO and reflections, ray traced GI with probe visibility, relocation and a time budget (finished 2026-12-22) | Dynamic GI (real-time probe GI and ray traced GI) is off at every preset: Paul's choice of 2026-11-29 and again 2026-12-22, by its cost (GI High added 2.4 ms in Desert Homestead and 3.4 ms in Overgrown Street on the owner's desktop). Lumen is on by default in Unreal 5. Changing that is Paul's call, with numbers |
| Ray tracing with dense meshes | The ray traced scene draws clustered meshes' copies, which are cuts of their clusters (VG6) | With all ray tracing on, Desert Homestead is 2% slower with clusters than without (97.6 against 99.5 fps) |

## Stages

One PR each, measured on the owner's desktop where it touches frame times or memory.

| Stage | What | Measured by |
|---|---|---|
| CA1 | **Textures by need.** Each surface texture keeps only the levels a view can read (from each item's size on screen and its texture density, as `vram/texture-need` worked out, brought up to main), and its larger levels are read from the cooked file only when a view wants them, so RAM holds what's drawn. A stress scene of generated 8K material sets | GPU and process memory, first frame and frame times, before and after, on the stress scene and Desert Homestead |
| CA2 | **One-step scanned-asset import.** Loose maps beside a model matched to its materials by name (BaseColor/Albedo, Normal, Roughness/Gloss, AO, ORM, Displacement, Opacity, Translucency), displacement as parallax height on models, translucency for plants, one asset's LOD files folded into one model (clusters make LOD files unnecessary), and the Import dialog saying what it found | Tests with generated files named as scanned assets are; then the owner's own downloads, in his projects folder |
| CA3 | **Clusters for cut-out meshes.** Cut-out primitives drawn by their cut through the same indirect draws with the cut-out pipelines; coarse levels kept from losing their leaves (a coverage-keeping error for cut-out clusters) | A dense cut-out stress scene and Overgrown Street's plants, frame times and pictures |
| CA4 | **Ray tracing with clusters.** Find and close Desert Homestead's 2% with all ray tracing on | Homestead RT all, clusters on and off |
| CA5 | **Lighting.** Real-time and ray traced GI measured on the cinematic stress scene and Paul's scenes with the GI time budget, then a decision for Paul: keep GI off by default, or on at Ultra (or High and Ultra) within a budget | PC runs, then Paul's choice |

Not planned: clusters for skinned meshes (characters aren't the case here; Nanite added skinning only in Unreal 5.5), a software rasterizer (VG7, measured not needed).

Rock, stick and debris generators, from the same message, are a separate piece of work.
