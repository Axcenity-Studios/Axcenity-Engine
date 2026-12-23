---
date: 2026-12-23
---
- **Fix: a player who joins after a breakable floor plan's window broke sees its pieces** (`procedural` `breakable::left_out` now takes broken parts out after they're made and their pieces cut, so the in-memory `:runtime/breakable-<hash>.glb` exists on every device; new net test `a_pane_broken_on_the_server_is_broken_on_every_device_and_for_a_late_joiner`, server + 4 players over loopback; 2026-12-23).
