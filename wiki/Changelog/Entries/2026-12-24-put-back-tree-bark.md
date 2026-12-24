---
date: 2026-12-24
history: Put Back… also returns Tree Studio bark an earlier Organize moved, even when no tree uses it yet
pages: Asset-Pipeline/Importers
by: Claude
---
- **Put Back… returns unused tree bark too** (`project::plan_put_back`): a set the older Organize made under `assets/trees` goes back even when no tree names it yet, because Tree Studio looks for its bark in the old place when a tree is grown and would write a second copy. Found on a copy of Overgrown Street, where `bark_pine` and `bark_smooth` stayed in their folders.
