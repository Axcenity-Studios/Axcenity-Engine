---
title: Audio
type: system
status: current
implementation: implemented
crates: [audio, core, sim]
source: [crates/audio/src/lib.rs, crates/audio/src/effects.rs, crates/audio/src/built_in.rs, crates/core/src/sound.rs, crates/core/src/sound/footsteps.rs, crates/sim/src/footsteps.rs]
docs: [docs/architecture/play-mode.md, docs/scripting/api-sound.md, crates/audio/CLAUDE.md, assets/sounds/footsteps/README.md]
verified: 2026-12-05
verified_commit: efae7ee
tags: [system/audio]
---

# Audio

> [!summary]
> `audio` plays project sounds through **kira 0.12**. Scripts never touch it: they queue `SoundAction`s (declared in `core::sound`, so `script` and the server don't link kira), and each host's `GameAudio` applies them after script steps, syncs every Sound's properties each frame, spatializes emitters against the camera as listener, routes through **SoundGroup buses with effects and ReverbZones** (Phase 52), and reports sounds that ended so scripts get `Ended`. The output opens lazily on the first play. **Implemented.**

## Architecture

```mermaid
flowchart LR
  LUA["Sound:Play() / Stop()"] --> Q["SoundAction queue<br/>(core::sound)"]
  W[(World: Sounds, SoundGroups,<br/>effects, ReverbZones)] --> MIX["core::sound mix<br/>(re-exported as audio::mix)"]
  Q --> GA["GameAudio::update<br/>(frame step 'audio')"]
  MIX --> GA
  CAM[Listener: camera] --> GA
  GA --> K["AudioEngine (kira)<br/>spatial tracks, group tracks, effects"]
  K -->|ended sounds| SR["ScriptRuntime::fire_sounds_ended"]
```

- **Spatial**: a Sound with `Spatial` on is an emitter at its nearest ancestor `Part`, `MeshPart` or `Terrain`, else `Sound.Position`; stereo panning and attenuation from `RollOffMinDistance` to `RollOffMaxDistance`.
- **Buses**: group tracks are rebuilt when their shape changes; Sounds move over. The editor's Mixer can mute and solo (`GameAudio::set_monitor`) without changing the world.
- **Ownership**: the player owns one `GameAudio` for its lifetime; editor Play owns its own and drops it on Stop, silencing its sounds. The Properties panel previews a Sound with a short-lived engine.

## Roll-off and occlusion (G8, PR #128)

`Sound.RollOffMode` (`Inverse`, `Linear`, `LinearSquare`, `InverseTapered`; curve in `core/src/sound/spatial.rs`): the audio engine sets each spatial track's volume itself every frame, gliding over 60 ms. `SoundService.Occlusion`: `sim::Occlusion` casts rays from the listener to playing spatial Sounds in earshot, weighing each anchored solid part and Terrain in between by its material and thickness (`wall_weight`, up to 3 plain walls; 2026-12-06), at most 8 Sounds and 6 rays each per frame, and hands the result to `GameAudio::set_walls`; `muffle` takes fractional walls. A character's parts never count (`occlusion::is_wall`, 2026-12-09): a controller anchors them, and in first person the camera is inside the player's own. The dedicated server skips it.

Sound portals (2026-12-23, `sim/src/portals.rs`): `Portals::refresh` (hosts call `Occlusion::refresh_portals` with `ScriptRuntime::door_openness` before the step) lists every PlanOpening's hole (`floor_plan::Plan::hole`, `to_world`; aperture `floor_plan::aperture`, owned by the floor plan code; shut weight the heaviest of its Leaf/Panel/Pane/Drum parts, and a window's Sash/Glass; a casement or awning window opens by how far it stands open) and every part with a `SoundPortal` attribute, rebuilding shapes when `World::structure_version` changes or every 120 calls. `through_portals` tries the 4 portals nearest the way when the straight one counts more than 0.05 walls: listener leg (cached a frame in `Legs`), sound leg (the portal's parts passed by), door shut weight times (1 - aperture), bend (`BEND` 1.2 x angle/pi) and narrowness (`NARROW` 0.3 per halving below `FULL_AREA` 20). The winner's walls go to `set_walls`; its apparent place (listener plus the way to the opening times the path's length) to `GameAudio::set_heard_from`, which `AudioEngine::sync` puts in place of the emitter's position (pan and roll-off). One-shots move `PlayAt.position` there. Worst case 4 portals x 2 legs x 6 rays more per Sound checked; the legs from the listener are shared.

Floor plan rooms (2026-12-23, `sim/src/rooms.rs`): `PlanRooms::refresh` (hosts call `Acoustics::refresh_rooms` with `Occlusion::portals` after refreshing those; only while `AutoReverb` is on) builds a `PlanRoomSound` for every `Layout::spaces` outline of every FloorPlan in the Workspace (rebuilt on `structure_version` or every 120 calls): floor area = middle-line area minus perimeter x half the wall thickness, height `WallHeight`, floor absorption from the PlanRoom inside it, walls and ceiling from the plan's wall material or `soundAbsorption`, and the openings whose middles lie on its outline (each a `RoomOpening`: area, shut soak, built aperture). Each refresh recounts absorption with the portals' live apertures (open = 1, shut = leaf/glass soak) and gives Eyring RT60 with the same CLUTTER 0.03 and 0.15-6 s clamp. `Acoustics::room` uses the listener's room (smallest containing) instead of the 14 rays, blended by the sky rays only. `sounds_elsewhere` (`Acoustics::sound_rooms` -> `GameAudio::set_sound_reverbs`) gives Sounds in another room that room's reverb; `AudioEngine::sync_sound_rooms` sets it on their `ZoneReverb` (blend 1) and `sync_zone` leaves those alone; `ring_one_shots` fills `PlayAt.reverb` before `hear_one_shots` moves the position. Cost: point-in-polygon per playing spatial Sound per room per frame; no rays.

Acoustics view (2026-12-23, editor `viewport/acoustics_view.rs`, View > View Mode > Acoustics): its own `Portals` (doors as saved) and `PlanRooms`, rooms tiled on a 2-unit world grid (bigger past 4,000 tiles), echo tinted on `HeatScale` log 0.25-4 s; with a Sound selected, `sim::Hearing::level_at` per tile at ear height (4.5), traced from the Sound out so the Sound-to-portal legs are shared (`Legs`), 64 tiles a frame, cached by (sound, position, structure_version). The colour ramp is shared: `render-types` `heat_ramp.rs` (`HeatRamp::{Turbo, Viridis}` 11 sRGB stops each, `sample`, `sample_linear`, `HeatScale::t`/`value`); the architecture plan's illuminance view (M7) mirrors the stops in WGSL. The legend goes through `viewport/legend.rs` `show`.

Material files say how a part treats sound since 2026-12-23: `soundInsulation` (dB as built, whatever the thickness; `insulation_walls` divides by `PLAIN_WALL_DB` 30) and `soundAbsorption` (0 to 1) override the `Material` table for occlusion, one-shots and room reverb alike (`sim::occlusion::wall_of` returns a `Wall { material, weight, absorption }`, reading the part's `MaterialVariant` through `Assets::material`). Presets: `core::sound::ACOUSTIC_PRESETS`, shown in the material editor's Acoustics section.

One-shots (`SoundAction::PlayAt`: footsteps, shots) are muffled the same way since 2026-12-23: the host calls `sim::hear_one_shots` on the frame's actions just before `GameAudio::update` (player `apply_audio`, editor Play), which writes each one's `walls` (up to 16 a call, `occlusion::walls_on_the_way`); `play_at` applies `muffle` with the air's cutoff. The ray ends 0.2 units above the sound, so the floor it was played on only counts from the other side, and then by `impact_weight` (`PlayAt.struck`, a footstep's ground): floorboards drum, a slab keeps steps back.

## Room reverb (2026-12-06)

`SoundService.AutoReverb` (on by default): `sim::Acoustics` casts 14 rays out from the listener (all at first, then 4 a frame), and from how many hit, how far and what (`absorption` by material) works out a reverb with Sabine's formula (`acoustics::room`). Sky overhead (the steep open-air rays reaching open air) fades it out, and rays pass through plants (`occlusion::cast_past_plants`, also used for occlusion). The host passes it to `GameAudio::set_auto_reverb`; `AudioEngine::sync_zone` puts it on every spatial Sound's zone reverb over `AUTO_FADE` (0.4 s) where no ReverbZone holds the listener, and skips changes too small to hear. One reverb for the listener's room, not per Sound. The same step finds how far out of doors the listener is (`Outside`: 32 rays over the upper half sphere, the share that reach open air and their mean way) while any Sound has `Outdoors` on; `GameAudio::set_outside` muffles those beds by it (up to 2 walls shut in) and places them out toward the openings on a spatial track. Kira's spatial track folds a sound to one (`as_mono`) before panning, so an `Outdoors` bed is spatialized only as much as the listener is shut in (`Outside::spatialization`): out of doors it keeps its stereo (2026-12-24, Paul: rain and ambience "sound like I am inside").

## Weather sounds (2026-12-07)

Rain, falling snow, wind and thunder with no Sounds placed (Paul's Overgrown Street feedback). `sim::WeatherSounds::step` (host audio step, player and editor Play) reads the eased Weather and the WeatherVolumes at the listener, `GlobalWind` (0.5 to 30 units/s), and SoundService's `WeatherSounds` and five volumes; thunder comes from `core::weather::lightning_flashes`, the CPU twin of `lighting.wgsl`'s `lightning()` (same beats and hashes on the game clock), delayed by the stroke's distance (600 units up, its glow 1400 units along its way). `GameAudio::set_weather` hands layers and strikes to the engine, which plays one `weather::WeatherSynth` (a custom Kira `Sound`: stereo filtered noise, rain drops as short noise ticks, a gusting state-variable band for wind, up to 4 thunder claps; no allocation on the audio thread, layers through atomics, strikes through a channel) on a track muffled by `Outside` like an outdoor bed, through a SoundGroup named `Weather` if there is one. The track isn't spatialized (that would fold it to one sound overhead); the synth makes its own width from `WeatherParams::set_heard`: both ears' own noise out of doors, folding to one sound panned toward the openings shut in. `sim::RainSurfaces` (inside `WeatherSounds`, so `step` takes the Assets) casts 24 rays down round the listener, 4 a frame, while it rains, and hands a `core::sound::rain::RainMix` (shares of Hard, Metal, Glass, Wood, Leaves, Soft, Water) in `WeatherLayers::surfaces`; hard ground, metal, glass, wood and water each play a looped 25-30 s stretch of a CC0 recording (`audio/src/rain_beds.rs` `RainBeds`, `assets/sounds/rain/`, built by its `build.sh`, decoded once on a thread of its own into 16-bit frames, about 13 MB; level `RAIN_BEDS` x rain^0.8 x share x `DROP_SOUNDS[..].bed`, read linearly between frames at the output rate), and leaves and soft ground tick (up to 40 drops at once, picked by share x `busy`). The first version (2026-12-24) gave every surface ticks and decaying sine rings; Paul heard metal as bells, glass as keys, wood as underwater and water as a blaster, so the hard surfaces went to recordings, chosen against other recordings of the same surface by third-octave spectrum and drop decay. Paul then picked two references (Pixabay, not shipped: only measured): metal is now a shed's tin roof from inside (2.6 dB from the reference's third-octave shape, drops falling 12 dB in 32 ms against its 25) and glass gentle rain on a window (3.1 dB), played at `GLASS_OUTDOORS` 0.8 out of doors and crossfaded by sqrt(shut in) to a fuller pane (`glass_inside.ogg`, `GLASS_INSIDE` 1.1) from inside a room. `RainSurfaces` also casts 2 level window rays a frame (8 ways, 10 units) while a roof is overhead: a Glass or Ice pane with open sky 0.5 past it adds to Glass by `WINDOW` / (1 + (d / NEAR)^2), and `through_windows` eases the indoor muffle toward `WINDOW_WALLS` 0.5 as glass nears a quarter of the rain heard. 2026-12-25 (Paul, Overgrown Street: inside, the rain was nearly silent and the windows weren't heard): an imported house is one MeshPart, so its panes are only its model's materials. `physics::raycast_faces` meets a MeshPart at its drawn triangles (a parry `TriMesh` per model and size, kept like the hulls, `KEPT_FACES` 256; built on the first ray, so the first rain near a big model costs its build once) and says which primitive, so `sim::rain_surfaces::is_glass` can read the material (see-through, `core::sound::rain::is_glass_name`, or the part's `GlassMaterials`), and the rain rays read roofs by `RainSurface::from_name`. Overgrown's houses (read on the PC 2026-12-25): one combined mesh each, glass only its primitive 0, material `Old_Glass` (BLEND, base colour factor 1, a 512 px RGBA texture averaging 47% opaque), so the name finds it; roofs are `Roof_Shingles` (hard). Window rays look for sky 0.5, 2 and 4 units past a pane (`PAST_THE_PANE`), past eaves. The weather track is muffled by `Outside::weather_walls` (`WEATHER_INDOOR_WALLS` 0.85, not the outdoor beds' 2: their 1 kHz low-pass left only `ROOF_BODY`'s rumble, A-weighted 15-20 dB under outdoors), with `ROOF_BODY` halved to 0.06 and `GLASS_INSIDE` 1.4; measured through the real engine chain: street -32 dB A, porch -34, by an open door -35, by a window -36, a shut room -36 (wood roof) to -42 (hard). Rain is mostly hiss (450 Hz to 7 kHz), patter and a small low body, tuned 2026-12-24 about 8 dB (A-weighted) under its first level after Paul found it loud and roof-like. `Acoustics` casts its open-air rays while `weather_sounds::weather_heard`. Everything else is synthesized, so it follows the weather continuously; the rain recordings only get quieter as it eases (a light shower on a tin roof is a downpour heard further off). Render tests in `render_tests.rs` (`rain_is_a_bright_hiss…`, `rain_out_of_doors_is_wide_and_bright…`, `thunder_rolls_in…`, `weather_is_dulled_indoors…`, `an_outdoor_bed_keeps_its_stereo…`).

## Footsteps (2026-12-05)

Characters' feet make sounds by the ground and the weather, with no script.

```mermaid
flowchart LR
  AN[animators step: foot sockets posed] --> FS["footsteps step<br/>sim::Footsteps"]
  FS -->|ray down| G["ground: part's FootstepSurface,<br/>MaterialVariant, maps, Material;<br/>Terrain layers by weight"]
  FS -->|eased Weather, WeatherVolumes,<br/>ray up for a roof, water| W[StepWeather]
  G --> L["core::sound::footsteps::layers<br/>dry + wet / mud / puddle / snow / slush"]
  W --> L
  L --> A["SoundAction::PlayAt per layer"]
  A -->|next frame's audio step| K["AudioEngine::play_at<br/>spatial one-shot + zone reverb"]
```

- **Finding steps**: `sim::Footsteps` (a frame step after `animators`, player, editor Play and test runner) watches each controller's character: a foot socket (Attachment with a `Bone` of `LeftFoot`/`RightFoot`) coming back down to the lowest it has been over the body's bottom after lifting is a step; without posed feet a step every stride, and with posed feet that haven't lifted for a second (`FEET_STILL`) one every two strides; a landing is both feet. Feet that lift are heard only as they land: until 2026-12-24 a made-up step also fell between two landings more than two strides apart, which every run was, and running galloped. Since 2026-12-25 only a character going somewhere steps: its pace is its distance from its place eased over 0.1 s (`PACE_TIME`, frame-rate free, jostling on the spot nets out) and it must be moving that frame too; strides and `FEET_STILL` count only while it moves. Before, the walk before a stop counted toward the next stride and time standing counted as feet not lifting, so a step was made up the frame a character set off again and on short nudges: steps heard at random. Two rays a step at most (ground, roof), none while standing.
- **The blend** is plain data in `core` (`footsteps::layers`): surfaces by share, then wetness (wet slap, mud, dulling, puddle splashes past ~0.55), snow (crunch from a dusting, hides the ground by 0.2 units), slush, wading, and tread by gait.
- **Playing**: `SoundAction::PlayAt` is a spatial one-shot with no Sound Instance (default `Inverse` roll-off 8 to 100 units, zone reverb, a SoundGroup if given), capped at 32. The 68 CC0 takes are built into the program (`built_in.rs`, `builtin:footsteps/` ids); a game overrides a set with Sounds in SoundService's `Footsteps` Folder. Settings: `SoundService.Footsteps`, `FootstepVolume`, attributes `Footsteps`/`FootstepVolume` on a character and `FootstepSurface` on parts, Models and TerrainLayers. `docs/scripting/api-sound.md` (Footsteps).

## Captions (2026-12-28)

- **What shows**: a playing Sound's `Caption`, heard where it carries (a spatial one within `RollOffMaxDistance` of the listener, any other anywhere), and the `text` of a line said with `PlayLipSync` and a Sound. `CaptionKind` Speech shows with `GuiService.Captions` (on by default), SoundEffect only with `CaptionSounds` too. `core::sound::captions` finds them (`heard`) and keeps them steady (`Captions`: two at most, nearest first, each up for its reading time); `sim::hear_captions` runs it in the player and editor Play after the sounds play; `ui::caption_items` draws them in the overlays (over the hotbar, above any touch control). **Decision:** captions live with the sounds, not in each feature, so announcements, dialogue lines and cutscenes share one system and one player switch. `docs/scripting/api-sound.md` (Captions).

## Dependencies

`core`, `assets` (sound files via `Assets::read_file`), `kira`, `mint`. Never reads project files directly. The footsteps' finder lives in `sim` (physics rays, `terrain` layer weights), which must not link `kira`.

## Performance

**Measured** (9950X3D, S10k with 50 looping sounds): Audio step 0.032 ms in editor Play. Kira mixes on its own thread, not counted in frame time.

## Testing

`crates/audio/src/render_tests.rs` hears the output through a capture backend (`AudioEngine` is generic over the backend), including `PlayAt`'s distance, group and cap. Footsteps: `core`'s `sound::footsteps` tests (the blend, every take ships), `audio`'s `built_in` test (every take decodes) and `sim`'s `footsteps_tests` (strides, posed feet, rain, snow, a roof, overrides).

## Limitations

- No HRTF; stereo panning only. Occlusion is ray-weighed walls plus one portal (doorway or window) at most: no sound through two openings in a row, no reflections off walls round a corner without an opening, and a hand-built door is a portal only with a `SoundPortal` attribute. Steps from other players' devices (sent over the network) carry no `struck`, so they don't drum through floors. Room reverb is one estimate for the listener's room (no early reflections per Sound); in a floor plan room it comes from the room's shape and materials, but a plan's ceiling is assumed (a room open to the floor above through a stairwell rings as if shut), furniture is only the fixed clutter, and two rooms joined by an open door don't share one decay (each rings with its own, the door only shortening it). Outdoor beds come in through openings found by 32 rays, so a narrow window can be missed.
- A file that can't be played is reported once, not every frame.
- Captions: walls don't hide a caption (a Sound heard faintly through one shows in full); a line said with PlayLipSync and no Sound shows nothing.
- Footsteps: puddles are guessed from wetness, not read from the drawn hollows (`scene`'s weather field is the GPU's); shelter is one ray up, so an open doorway under a roof edge counts as covered; ice and glass sound like concrete (no CC0 takes yet); prints already pressed in the snow don't change the crunch.

## Related documentation

`docs/scripting/api-sound.md`, `docs/architecture/play-mode.md` (Audio, Mixer); [Frame schedule](Frame-Schedule.md)
