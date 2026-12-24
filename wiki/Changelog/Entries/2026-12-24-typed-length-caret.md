---
date: 2026-12-24
---
- **Typed length caret draws** (editor `viewport/typed_line.rs`; found by the exact-numbers work, PR 1478): while a length is typed for a wall or railing run, the ghost line's label showed its caret `▏` (U+258F) as an empty box, since the editor's font hasn't got it. It's a plain `|` now (`12| ⏎`). `docs/editor/floor-plans.md`.
