---
date: 2026-12-25
---
- **Style menu stops filling the Console with model errors** (`editor` `app/style_pictures.rs`, Paul 2026-12-25: "Could not load the model `:runtime/swept786.glb`" over 350 times): the pictures keep their generators until the draw list is built and read through their own `PreviewAssets`, with the roof coverings and wall finishes a style uses held in memory, so nothing they draw reaches the Console and nothing is written into the project.
