---
date: 2026-12-24
history: Character Studio stays smooth while you turn and zoom; floor shadows without TAA lose their sawtooth copies
pages: Engine-Systems/Rendering
by: Claude
---
- **Character Studio navigating** (`editor` `character_workspace/direct.rs`, `shell.rs`): the studio no longer rebuilds its CPU depth picture of the dressed character (15 to 25 ms) every frame while the camera moves. The feature tint and handles step aside while you turn or zoom and come back when you stop; when only the idle sway moved, the old picture is kept and the new one is made on another thread. Level of detail was not the cause. Details: `docs/development/character-studio/architecture.md`.
- **Shadows without TAA** (`render` `lighting.wgsl`; Character Studio's preview, MSAA, FXAA, Off, a headset): contact shadows reach 1 unit instead of 4 and fade at their end, and the soft-shadow filter fades its blocker search in and blurs with a 48-sample spiral, so a leg's shadow no longer has stacked sawtooth copies of its outline beside it. With TAA nothing changed. Details: `docs/rendering/shadows.md`.
