---
date: 2026-12-23
by: Claude
---
- **The dedicated server's `main.rs` split into three more files** (`crates/server/src/`). `main.rs` went from 3,136 lines to 1,427. The command line (`USAGE`, `Arguments` and its parsing, the `AXC_*` environment variables) is now `arguments.rs`. The console's commands (`obey` and the player, ban-history and save helpers it calls) are now `commands.rs`. The inline tests are now `tests.rs`. The code moved as it was: only `use` lines and `pub(crate)` on what the other files call were added, `rooms.rs` calls `crate::commands::obey`, and `npc_tests.rs` imports `ClassName` itself. No behaviour changed.
