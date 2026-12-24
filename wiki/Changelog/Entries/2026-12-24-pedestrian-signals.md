---
date: 2026-12-24
history: Pedestrian signals: a PedestrianSignal with the hand, the walking person, a countdown and a push button, following a TrafficSignal
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **PedestrianSignal** (`procedural/src/signals/pedestrian.rs`, generator): Insert ▸ Pedestrian Signal (follows the TrafficSignal selected). A 16 in head (hand in Portland orange, person in lunar white, seven-segment countdown) on an aluminium post or clamped to a pole, a push button with its R10-3 sign and a ProximityPrompt. Follows its `Signal`: WALK for `WalkTime`, the flashing hand counting down to the yellow, then the steady hand; Manual for scripts. Lamps switch between shared lens models in `Generators::run_signals`, like a traffic signal's. Details: `docs/editor/traffic-control.md`.
