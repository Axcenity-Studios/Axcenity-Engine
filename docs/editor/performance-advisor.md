# Performance Advisor

View > Panels > Performance Advisor (performance initiative PI-5). It says what makes the open world slow, with the evidence for each finding, and offers fixes that are previewed, confirmed and undone as one step. The user's page is `documentation/reference/performance-advisor.md`: one heading per rule, which **Learn more** opens (`Rule::heading`, `Rule::anchor`; a test checks every rule has its heading).

## Where it lives

- `crates/editor-advisor` (`axcenity-editor-advisor`, imported by the editor as `crate::advisor`): the rules (`rules.rs`), the Play watcher (`watch.rs`) and the panel (`panel.rs`). It depends on `core`, `assets`, `physics` (assemblies), `render` (`RenderStats`) and `editor-kit`, and never on the editor.
- `crates/editor/src/app/advisor.rs`: Analyze (gathers the inputs), Select, Learn more (`StartScreen::open_page`, Help > Learn), and applying fixes. Play's hooks are in `app/session.rs`: `advisor_play_started` after Play starts, `Advisor::play_frame` each Play frame, `Advisor::play_stopped` at Stop (on the server's world, whose Instances keep the edit world's IDs).

## Inputs

`advisor::advise(&Inputs)` reads:

- `frame`: the viewport's last drawn frame (`EditorApp::last_drawn`, edit mode or Play) with the effective graphics settings' texture and mesh budgets.
- `scripts`: the Profiler's Scripts tab recording (`Profiler::script_profile`, its work rows). Recording only happens while Record is on there.
- `still`: what the last Play test's `PlayWatch` found.
- `world` and `models`: the edited world, and `LodReport`s of the models that are loaded (`Assets::model_ready`, never loading anything).
- `looks` and `sky_image`: `LookReport`s of the same loaded models (each distinct material's average albedo from its texture's stored `sampled_average`, roughness, whether a map varies it; `assets/src/model/look_report.rs`, nothing decoded) and Lighting's sky image if it's loaded (`Assets::sky_image`).

It returns the findings, measured first and then by severity, and notes on what it couldn't look at (no frame drawn, no script recording, no Play test or one under 5 s, models not loaded yet).

## Measured, rules of thumb and look

Every `Finding` has a `Basis`. **Measured** findings come from a measurement on this computer: a frame's `RenderStats`, a Play test, a script recording. **Rules of thumb** (`Basis::Heuristic`) are counted from the world and its models, not timed. **Look** findings (`Basis::Look`, `look.rs`; realism roadmap 2026-12-06) are about how real the world looks, not its speed: its content and setup, none of it costing frame time. The panel shows the three in sections of their own (the look ones last, under "How real it looks"), and the user page explains each. No finding states a gain: `Finding::estimate` exists for a rule that can say one fairly, is shown as "Estimate, not measured", and no rule sets it yet. The confirm card says what a fix gains isn't measured and points at Profiler reports (unless every fix it applies is a look fix).

## Rules and thresholds

| Rule | Basis | Fires when | Severity | Fix |
|---|---|---|---|---|
| Many draw calls | Measured | `draw_calls` > 2,000 (`DRAW_CALLS_MANY`) | High > 5,000 | None |
| Shadows take most draw calls | Measured | cascades + lamp shadow draws > half of `draw_calls`, and `draw_calls` > 1,000 | Medium | None |
| Textures over their memory budget | Measured | `texture_bytes_wanted` > texture budget | High at 1.5× | None |
| Meshes over their memory budget | Measured | `mesh_bytes` > mesh budget | Medium | None |
| A script held up a frame | Measured | a work row's `longest` ≥ 8 ms (`HITCH_MS`) | High ≥ 33 ms | None |
| Scripts that take the most time | Measured | a work row ≥ 25% of the scripts' time and ≥ 50 ms | Low | None |
| Unanchored parts that never moved | Measured | a Play test ≥ 5 s (`MIN_SECONDS`) and watched assemblies that stayed within 0.05 units and 1° | Medium ≥ 500 parts | Anchor them |
| Detailed meshes without simpler copies | Rule of thumb | a used model's `LodWarning::Missing` triangles, or `HeavyAtDistance`, ≥ 10,000 (`LOD_TRIANGLES`); 8 models at most | High at 1 M triangles placed | None |
| Many lamps cast shadows | Rule of thumb | more than 8 enabled lamps with `Shadows` (`SHADOW_LAMPS`) | High > 24 | Shadows off on lamps with `Range` ≤ 8 units (`SHORT_REACH`) |
| A big world without streaming | Rule of thumb | `StreamingEnabled` off and > 20,000 BaseParts in the Workspace (`STREAMING_PARTS`) | Medium | None (clients' scripts would need `WaitForChild`) |
| A Model that streams all at once | Rule of thumb | streaming on and a `Partition` unit over `LARGE_UNIT` members | Medium | None |
| Colours too bright, dark or saturated | Look | a loaded model's non-metal, opaque, plain Standard material without glow, or a part's `Color` (not MeshPart, Neon, Glass or Metal, `Transparency` < 0.5, no SurfaceAppearance inside, no `MaterialVariant`, not `Water`), has sRGB brightness < 30 (`ALBEDO_DARKEST`) or > 240 (`ALBEDO_BRIGHTEST`), or HSV saturation > 0.9 (`ALBEDO_SATURATION`) at value > 0.6 | Medium | None |
| Materials with one roughness everywhere | Look | ≥ 3 (`FLAT_ROUGHNESS_MATERIALS`) and ≥ half of the loaded models' textured opaque Standard materials have no roughness map (a built-in `surface` counts as one) | Low | None |
| The sun is away from the sky picture's sun | Look | `SkyImage`'s sun (`SkyImage::sun_direction`: the pixels within half the brightest's light, when it's ≥ 20× the upper half's median, `CLEAR_SUN`) > 10° (`SUN_SKY_DEGREES`) from `core::sun::sun_direction(ClockTime, GeographicLatitude)` | High | `ClockTime` and `GeographicLatitude` from `core::sun::time_of_day_for` (rounded to 0.01) |
| Exposure set by hand | Look | `AutoExposure` off and `PostProcessingEnabled` on | Low | `AutoExposure` on (caution names any `ExposureEffect`s it overrides) |
| No colour grading | Look | no `ColorCorrectionEffect` in Lighting and no `GraphicsVolume` in the Workspace | Low | None |

## The Play watcher

`PlayWatch::start` takes the game's unanchored BaseParts in the Workspace, groups them into assemblies with `physics::assembly`, and leaves out what something could move later without this test showing it: characters (a Model with an Avatar or a character controller), Tools, seats, parts out of the world, parts with a script, mover, joint, InteractPrompt or Clickable inside, parts a joint or mover holds through an Attachment, parts of a weld that can break or is off, and assemblies welded to a part that isn't watched. Each frame it looks at a sixtieth of the parts (each about once a second), skipping a part whose `Instance::motion_revision` hasn't changed; `finish` looks at all of them once more. A part 0.05 units or 1° from where it started has moved; a destroyed one counts as moved.

## Fixes

A `Fix` is property `Change`s, each with the value it replaces. Apply (one fix, or the ticked **Batch** ones together) shows a confirm card first: the count of properties and objects, each fix's caution, and that the gain isn't measured. `EditorApp::apply_advice` keeps only the changes whose property still holds `before` (`Change::still_applies`), makes them with `change_many` between two `History::seal`s, so it is one undo step never merged with an edit before it, says in Output how many values it left alone, and analyzes again. The panel's Undo works while that step is the last one. Fixes are off during Play.

## Tests

- `crates/editor-advisor/src/tests.rs`: each rule's numbers, basis and severity, the lamp fix's changes, `still_applies`, the watcher (a falling part, a part that settles less than the tolerance, welded pairs, a hinged door, a character, a part welded to an anchored one), the short-test note, the order, the documentation headings, and the panel drawing at 260 points.
- `crates/editor/src/app/advisor_tests.rs`: a lamp fix as one undo step that leaves a value changed by hand alone, fixes waiting for Stop, and a real Play test (no gravity) finding a loose part that never moved, anchoring it and undoing.
