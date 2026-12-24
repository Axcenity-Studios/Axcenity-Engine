---
date: 2026-12-24
history: The Scene View keeps a sliding bar and the first-run note while its shaders finish after the loading screen's 60 s
pages: Architecture/Execution-Lifecycle
by: Claude
---
- **Scene View shader wait** (`loading::paint_scene_view_wait`, `viewport.rs`): once the loading screen lifts at `FINISHING_LIMIT` (60 s), a Scene View whose renderer is still compiling its pipelines showed "Setting up the Scene View's shaders…" as still text for as long as they took, so a slow first open after an update looked frozen. It now has the loading screen's sliding bar and the note that shaders are compiled the first time an engine version runs. Found in a cloud check (Xvfb + lavapipe, caches off); on the Fedora PC a cold radv compile took about 51 s, just under the limit.
