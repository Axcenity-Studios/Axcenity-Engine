---
date: 2026-12-25
---
- **↺ sets a setting back to how it starts, and whole sections reset** (`editor` `properties.rs` `normal_values`, `project` `templates.rs` `new_project_values`): Properties' ↺ on Lighting, the other services and the sky in Lighting now goes back to what a new project starts with (Auto Exposure on, Neutral tone mapping, the template's time of day), not the class's raw default, so a new project reads as unchanged. Range and start-and-end rows reset both ends, and each section's header has a ↺ that sets every changed setting in it back as one undo step. Also fixed section preset menus (Exposure, Atmosphere, Clouds, Color Grade), whose pick never reached the panel. `docs/editor/selection.md`.
