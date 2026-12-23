# `sim`

- The frame every host runs (roadmap M1): `Sim` is the simulation state, `Schedule` the data-driven step order, `HostIo` what differs per host (input, sound, network, drawing). Behaviour: `docs/architecture/frame-loop.md`.
- `sim` must not depend on `render`, `wgpu`, `egui`, `winit`, `kira` or `cpal`: the dedicated server links it. Check with `cargo tree -p axcenity-sim -e normal`.
- A step's place in `STANDARD` (`steps.rs`) is the player's order. A host that differs is listed in `DRIFT` with the reason; `golden.rs` fixes each host's order, so a change there is a deliberate behaviour change.
- `occlusion.rs` (roadmap G8): `Sim::occlusion` counts walls between the listener and a few spatial Sounds each frame (a fixed ray budget); hosts with audio step it and call `GameAudio::set_walls`. `one_shots.rs`: `hear_one_shots` writes the walls into the frame's `SoundAction::PlayAt`s just before the host's audio update. `portals.rs`: doorways and windows sound comes round through (floor plan openings, `SoundPortal` attributes); hosts call `Occlusion::refresh_portals` with the script runtime's `door_openness` first and pass `heard_from` to audio.
- `footsteps.rs`: `Sim::footsteps` finds feet landing after the Animators (the `footsteps` step) and queues `SoundAction::PlayAt`s by ground and weather (`core::sound::footsteps`); hosts play them with `Sim::take_sound_actions`. Behaviour: `docs/scripting/api-sound.md` (Footsteps).
- Bench step names (`LAPS`) stay as `docs/benchmarks.md` lists them, so runs can be compared.
- `climate` step: `Sim::climate` (`core::climate::ClimateSim`) moves Lighting's Climate on and writes the Weather and Season before the Heartbeat; a following device skips it (`docs/rendering/climate.md`).
