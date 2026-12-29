---
date: 2026-12-29
---
- **Ferries hum, sound their horn and clank their ramps** (`crates/procedural/src/ferry/sounds.rs`, `Rig::sound` in `ferry/run.rs`). Three sounds synthesised in code (no outside files): a two-second engine loop whose tones are whole numbers of cycles so it loops without a click, a two-note horn, and a ramp's hydraulics ending in a clank. Sounds on the hull and ramps play them: the engine's Volume and PlaybackSpeed follow the ferry's speed, the horn when it leaves a slip, a ramp's sound when it starts to swing. `docs/editor/ferries.md`.
