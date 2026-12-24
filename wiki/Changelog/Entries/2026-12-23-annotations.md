---
date: 2026-12-23
---
- **Review pins and dimensions** (classes `Annotation` and `Dimension`, `core/src/annotations.rs`, Build > Measure > Pin and Keep as Dimensions; engineering toolkit M9). A pin is a note in the world with a label, text, a status (Open, In Progress, Resolved), an author, a time and the object it is about; a dimension is a line with its length kept from the Measure tool. **Decision:** both are ordinary saved instances in the Workspace's Annotations folder, drawn by the editor only, so notes travel with the world file, merge through Collaborate like any other change and need no review server; they stay out of games. `docs/editor/annotations.md`.
