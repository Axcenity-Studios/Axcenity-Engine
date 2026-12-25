---
date: 2026-12-25
---
- **A model error that comes again is one Output line with a count** (`assets` `lib.rs`, `editor` `output.rs`): load errors for models made in memory (a floor plan's trim and rails, roads, signs: `:runtime/…`) name them as one family with the number as `*` and say they were let go after what made them made them again, instead of telling the user to use a path inside the project folder; the editor adds model errors with `Output::error_repeating`, which counts a repeat on the error's line (the count pill) instead of adding it again. Paul got the same error more than 350 times while working on a floor plan house (from the Style menu's pictures, fixed in the floor plan panel's work). `docs/editor/shell.md`.
