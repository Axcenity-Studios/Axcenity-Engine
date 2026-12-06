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

## Follow-up runs (2026-12-06, main at 6bc7d7d93)

After the jitter fix (#818), moving players between rooms (RP-04, #822) and the hub (RP-03, #824 #825) merged, these ran on the same machines with release builds of main.

| Run | Machines | Result |
|---|---|---|
| F again: `--emulate 120,30` | server and 3 bots on the Fedora PC (the VM's bots were an older build that can't join the new server) | Pass: 17 of 17 summaries 3/3, no speed flags or kicks, character drift ≤ 4.0, round trip about 262 ms, 0 corrections |
| F again: `--emulate 120,30,5` (5% loss) | same | Pass: 17 of 17 summaries 3/3, no flags or kicks, character drift ≤ 4.7, 5.2% loss, 14 corrections. The ball drifted past 5 units twice (5.5 and 6.9) |
| Lobby to match with `TravelService` | panel on the VM (instanced), 3 bots on the PC | Pass: all three landed in room 1, and 3 s later each was moved to a room of its own (2, 3, 4). `GetArrivalData` gave each one `from = "lobby"` and room 1's ID and name; `MoveFailed` never fired. A bot's own `TransferRoom` was refused ("This game moves players between rooms itself.") and it stayed connected |
| `HubService` across computers | a server on the VM with `--hub 0.0.0.0:47830`, one on the PC with `--hub-join` and the same secret | Pass: each heard the other's message every 5 s and saw both presence keys; when the PC's server stopped, the VM's saw its key go |
| Panel server rebuilt | Debian bookworm container build, uploaded to the panel | Pass: `[READY]` in instanced mode; 2 bots matched 2/2, and room `[SYNC]` lines now say which room they came from |

The same `120,30` settings kicked every bot before #818. Bots can't ask for a room by themselves, so the travel run used a 15-line change to the bots that wasn't committed.

Found:

- **A refused room move didn't say whose it was**: the server printed "A move between rooms was refused: …" with no player or room. It now prints the line in the player's room with the connection's address or account (this change).
- **Right after the panel's Restart**, its API still says "running" from the old process; wait for `[READY]` in the console instead.
- The bots' "N of M bots in" line still lags the server, as before.

The panel server is back on this game in rooms of 16, on the new build.
