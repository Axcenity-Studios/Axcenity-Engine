---
date: 2026-12-25
---
- **Script checks keep the old Luau type solver** (`editor` `luau_check.rs`, `autocomplete.rs`): every `luau-lsp analyze` run passes `--flag:LuauSolverV2=false` and Set Up VS Code Autocomplete sets the same flag. From luau-lsp 1.71.0 the new solver is on by default and gives up on the engine's definitions ("Code is too complex to typecheck!" at `Instance.new`'s overloads), so a newer luau-lsp found on the PATH or in VS Code checked nothing. `docs/editor/scripts.md`.
