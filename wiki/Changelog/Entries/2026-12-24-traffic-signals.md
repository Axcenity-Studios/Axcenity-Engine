---
date: 2026-12-24
history: Traffic signals: a TrafficSignal on a mast arm, pedestal or span wire whose lamps cycle, flash or follow a script
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **TrafficSignal** (`procedural/src/signals.rs`, generator): Insert ▸ Traffic Signal, facing the camera. Heads of 12 in LED sections with tunnel visors and yellow-bordered backplates on a tapered galvanized mast arm, an aluminium pedestal or a span wire between wooden poles; optional left turn head (arrows or flashing yellow arrow), pole head and preemption detector. Lamps are MeshParts switched between shared lit and dark lens models by `Generators::run_signals` each frame, from the time of day (`Offset` staggers a cross street), so every device agrees without replication; `Mode` Cycle/FlashingYellow/FlashingRed/Dark/Manual and `Light` for scripts; those settings are out of the signature, so the signal is never remade for them. Details: `docs/editor/traffic-control.md`.
