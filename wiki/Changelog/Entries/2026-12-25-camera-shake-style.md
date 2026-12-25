---
date: 2026-12-25
---
- **Camera's rig shake is `ShakeStyle`** (`core` `class.rs`, `renames::SAVED_MEMBERS`): it was a property called `Shake` beside Camera's `Shake(intensity, duration)` method, and luau-lsp rejects a type with a property and a method of one name, so the whole definitions file failed to load and script tabs had no engine API. Worlds and sequences saved with `Shake` still load. `no_type_has_a_property_and_a_method_of_one_name` checks the definitions without luau-lsp. `docs/editor/transforms.md`.
