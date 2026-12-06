# Multiplayer across computers (Roblox parity RP-01)

Paul asked on 2026-12-06 to confirm that multiplayer works between several computers over each way of connecting, using the Pterodactyl panel on the test VM where it helps, with moving characters and changes that stay the same on every device. The game is `crates/samples/projects/multiplayer-check` ([networking.md](../architecture/networking.md#checking-a-game-stays-the-same-on-every-device)). A run passes when every `[SYNC]` summary has all players matching, none not reporting, no `MISMATCH` line, and bots at 0% loss.

| Setup | Machines | Result |
|---|---|---|
| Dedicated server and 3 bots on one machine (debug builds) | cloud container | Pass: 6 of 6 summaries 3/3 match, drift ≤ 3.8 units, 0% loss, round trip 34 ms |
| A. Pterodactyl panel server, one world (`--server-mode single`) | server on the test VM's panel (Wings container), bots on the Fedora PC | Pass: every summary all players match, 0% loss |
| B. Pterodactyl panel server, rooms of 4 (instanced, 2 rooms filled) | panel on the VM, bots on the PC | Pass in both rooms |
| C. Dedicated server on the PC, bots on the VM | Fedora PC and Ubuntu VM | Pass; one character drift spike of 171 units on a fall reset (teleport), back to normal the next summary |
| D. Relay, hole punched and `--no-punch` | relay and host on the VM, bots on the PC | Pass both ways |
| E. LAN discovery, `--insecure` | VM and PC on one LAN | Pass |
| F. `--emulate` 60 ms ±15 ms jitter, 5% loss | VM server, PC bots | Pass |
| F. `--emulate` 120 ms ±30 ms jitter, 5% loss | VM server, PC bots | **Fail**: Shield's `net.movement.speed` check flagged and kicked every bot (moved 2.66 against 2.11 allowed). ±15 ms jitter gave 2 flags; a steady 285 ms gave none, so bunched packets after jitter set it off, not delay |
| G. Server killed and started again | panel on the VM, bots on the PC | Pass: bots rejoined in about 16 s and matched again |

All runs used release builds of the branch's first commit. The server for the panel was built in a Debian bookworm container, because a server built on Fedora needs a newer C library (2.44) than the VM (2.43) or the panel's image (2.39) has.

## Found

- **Jitter kicks players** (F): jitter reorders a device's character updates, and the server took a late one after a newer one, moving the character back and then forward again and charging both moves to its speed. Fixed: an update older than one already taken is dropped (`CharacterCheck::fresh`); `jitter_tests.rs` runs three players under the same 120 ms ±30 ms, 5% loss and flagged all three before the fix, none after.
- **The panel's Restart** sends Ctrl+C, so players are told "The server is shutting down." and don't come back on their own; a plain kill (G) lets them rejoin.
- **Room lines didn't say which room** a `[SYNC]` summary came from: a room's script output now starts `room <id>: ` like its network lines (this change).
- The bots' progress line lags the server's summaries by a few seconds; it doesn't change a result.

A panel server running this game in rooms of 16 was left on the test VM for joining by hand.
