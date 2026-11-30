# Scripting coverage: what the editor controls that scripts can't

Paul's request of 2026-11-30: the script editor should account for every controllable aspect of the editor, including the newer systems (weather and the rest). This is the audit and the plan (stages SC1–SC6).

## How scripts reach the engine today

- **Every Instance property is scriptable.** `instance.rs` reads and writes any property core declares (`ClassName::default_properties`), with enum items checked against their enum. A new class or property is scriptable the day it lands, with nothing added to `script`.
- **The editor's scripting support is generated from one list.** The luau-lsp definitions (`definitions/axcenity.d.luau`), code-tab completion and signature hints (`editor/src/script_completion.rs`), hover docs, F1 and the API Reference page all come from `api_reference()` (`definitions.rs`). `every_property_has_a_description` and `every_event_has_a_description` fail when a core property or event has no description, so nothing in core can be left out of the docs.
- **Methods are hand written**, per class (`ClassMethods`; game systems' `methods`), and each is declared in `definitions/tables.rs` (`described_fields_and_methods_exist` checks each declared one exists).

So Weather, WeatherVolume, Clouds, Atmosphere, the post effects, GraphicsVolume, Biome, ScatterRule, TerrainLayer, TerrainPath, BuildingGenerator, Spline*, FaceControls, HumanoidDescription, motion matching (`Animator:SetTrajectory`), Steam hosting (`NetworkService`), environment presets (`Lighting:TransitionToPreset`) and every other property-shaped feature were already covered. Procedural generators (`procedural::Generators::update`) run on every device in `ScriptRuntime::step` and rebuild when their inputs change, so a script changing a BuildingGenerator's or SplineScatter's properties regenerates it; terrain ScatterRules too.

## Gaps (editor actions that aren't properties)

| Area | What the editor does | What scripts had | Stage |
|---|---|---|---|
| Graphics settings | Settings > Graphics: texture budget, ray tracing distance, ray traced shadow resolution, shadow LOD, screen-space reflections, camera reflection probe, dynamic resolution's lowest and highest scale | `UserGameSettings` lacked those 7 (the rest were there) | SC1 |
| Terrain | Terrain Studio: Sculpt (raise, lower, smooth, flatten, stamp, noise, holes), Materials (paint, water, auto materials), Terrain (generate, erosion, masks), Biomes and Terrain Paths applied, Scatter pane foliage | No Terrain methods at all: not even the ground's height, material or water at a point. Biomes already apply wherever the ground is read (the material rules weigh them), but a TerrainPath's flattening and paint were applied only by the editor's button. Clients keep their own copy of the terrain, so edits need sending | SC2 (queries), SC3 (edits, replicated) |
| Weather | Weather inspector: one-click presets (Clear, Drizzle, Rain, Storm, Light Snow, Heavy Snow, Blizzard, Wet After Rain) and saved profiles; interior/exterior mask paint | Properties only; environment presets cover some looks through `Lighting:TransitionToPreset`, but not the inspector's presets, and nothing answers "how wet or snowy is it here?" (the blend with WeatherVolumes is in `scene`, which `script` doesn't link) | SC4 |
| API Reference examples | Insert example, F1 | Examples stop around mid-November: none for Weather, WeatherVolume, Clouds, Atmosphere, Terrain, Biome, ScatterRule, BuildingGenerator, Spline, FaceControls, Sequence, NetworkService, UserGameSettings, DataLayerService, environment presets, motion matching | SC5 |
| Blocks | — | Weather, environment presets and terrain only through the generic "set property" block | SC6 |

Editor-only by design (not gaps): baking probes and LODs, importing, Model Studio, the Material and UI editors, Character Studio's editing (a game changes a character through `HumanoidDescription`), Version History and Collaborate. Edit-mode plugins reach the world through the same API (`edit.rs`), so the Terrain methods of SC2 and SC3 serve plugins as well.

## Work in other threads (2026-11-30)

Grass (wild grass and weeds), seasons, the tree generator, Character Studio on MakeHuman and the weather realism fix (#524) are being built in their own threads. What they add as Instance properties is scriptable and documented automatically; SC4 is agreed with the weather thread before touching `scene/src/weather.rs`.

## Stages

- **SC1**: this audit; `UserGameSettings` `TextureBudget`, `RayTracingDistance`, `RayTracedShadowResolution` (`Enum.RayTracedShadowResolution`), `ShadowLOD`, `ScreenSpaceReflections`, `CameraReflectionProbe`, `DynamicResolutionMinScale` and `DynamicResolutionMaxScale`; the graphics blocks offer them.
- **SC2**: Terrain queries: `GetHeightAt`, `GetNormalAt`, `GetSlopeAt`, `IsHoleAt`, `GetMaterialAt`, `GetMaterialWeightsAt`, `GetBiomeAt`, `GetWaterLevelAt`, `IsUnderwater` (`script/src/terrain.rs`).
- **SC3**: Terrain edits from scripts: `Raise`, `Lower`, `Smooth`, `Flatten`, `PaintMaterial`, `ErasePaint`, `CutHole`, `FillHole`, `SetWater`, `RemoveWater`, `AddFoliage`, `RemoveFoliage` and `TerrainPath:Apply`, each one stamp of the Terrain Studio's brush. A server Script's edits go to every player as whole chunks (`net::terrain_sync`, `Message::TerrainPatch`, protocol 17), late joiners included. Left to the editor: stamps, noise, generation, erosion and masks (whole-landscape tools; a game that wants them can build the shape from Raise and Flatten). Replays don't record terrain edits yet.
- **SC4**: `Weather:ApplyPreset(name, seconds?)`, `GetPresetNames` and `GetWeatherAt(position)`. The presets, what a Weather asks for and the WeatherVolumes' reading (with `inside`, lighting.wgsl's blend) moved from the editor and `scene` into `core::weather`, which all three read (agreed with the weather thread). `GetWeatherAt` doesn't count roofs or painted Interior cells, which only the GPU finds. Saved custom profiles stay the editor's (per-project files).
- **SC5**: API Reference examples (Insert example, F1, `documentation/api/`) for Weather (`ApplyPreset`, `GetWeatherAt`, `Precipitation`), WeatherVolume, Clouds, Atmosphere, Terrain (queries and edits), TerrainPath, Biome, ScatterRule, BuildingGenerator, Spline, FaceControls, Sequence, NetworkService, UserGameSettings, DataLayerService and motion matching (`Animator:SetTrajectory`). Environment presets already had one (`Lighting.TransitionToPreset`).
- **SC6**: friendly blocks for weather, environment presets and terrain (Looks): set weather to *preset* (over … s), change environment to … (over … s), *Raise/Lower/Smooth/Flatten* terrain at … radius … by …, and *CutHole/FillHole/RemoveWater/ErasePaint/RemoveFoliage* at … radius …. Each comes back from typed Lua as the same block, in the block editor and the node graph.
