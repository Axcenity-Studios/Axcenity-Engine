# Multiplayer across computers (Roblox parity RP-01)

Paul asked on 2026-12-06 to confirm that multiplayer works between several computers over each way of connecting, using the Pterodactyl panel on the test VM where it helps, with moving characters and changes that stay the same on every device. The game is `crates/samples/projects/multiplayer-check` ([networking.md](../architecture/networking.md#checking-a-game-stays-the-same-on-every-device)). A run passes when every `[SYNC]` summary has all players matching, none not reporting, no `MISMATCH` line, and bots at 0% loss.

| Setup | Machines | Result |
|---|---|---|
| Dedicated server and 3 bots on one machine (debug builds) | cloud container | Pass: 6 of 6 summaries 3/3 match, drift ≤ 3.8 units, 0% loss, round trip 34 ms |

Runs across computers follow as they finish.
