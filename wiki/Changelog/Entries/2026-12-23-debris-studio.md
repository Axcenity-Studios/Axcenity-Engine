---
date: 2026-12-23
history: Specialized editors lists the Debris Studio tab
pages: Editor/Specialized-Editors
by: Claude
---
- **Debris Studio tab** (new `editor` `debris_studio.rs`, `Pane::DebrisStudio`, `StudioId::Debris`; `app/debris.rs` `make_into_project`, `debris_studio_pane`; Paul 2026-12-23: Tree Studio's sliders were overwhelming without icons or explanations). Shapes one `.axdebris` recipe with a live preview: environment and kind chips (another environment opens the piece's twin), Shape and Look sections where every setting has an icon, a hover line and words for its two ends, and rarely used rock settings folded under More. Each edit is made on another thread once the slider is let go and written straight into the project (recipe, model and maps), and the model goes to `Assets` with its maps in memory so every copy redraws and is resized by as much as the model changed. **Decision:** save as you go (no unsaved state, like the Sequencer) and the tab's own undo stack, one step per drag, as the Tree Studio. `docs/editor/debris.md`.
