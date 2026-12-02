---
description: "The game's side of Axcenity Shield, its multiplayer protection, from game:GetService(\"ShieldService\") in a Script (a ClientScript gets an error: a player's device is never trusted with it)."
---

# ShieldService

The game's side of Axcenity Shield, its multiplayer protection, from `game:GetService("ShieldService")` in a Script (a ClientScript gets an error: a player's device is never trusted with it). Exceptions let a player do more for a while without being flagged; orders warn, restrict, kick or ban through the same safeguards as the game's enforcement ladder (a ban needs a proved identity, a ban for good needs sure evidence from two rules, the cap on actions a minute, a dry run), and each is kept as evidence, decided by `script`. Nothing here lowers protection: turning Shield off, changing evidence and lifting bans stay with the game's `shield.json` and the server's console. Calls are carried out at the end of the frame; a call Shield refuses (such as a restriction longer than a day) is a warning in the server's log.

### Properties

#### PlayerFlagged

```luau
ShieldService.PlayerFlagged: Signal
```

Fires when the server caught what a player's device sent breaking a rule: `function(player, reason, rule) ... end`, `rule` being the Shield rule's name, such as `"net.rate.remote"`. `Players.PlayerFlagged` fires too, without the rule.

#### ActionTaken

```luau
ShieldService.ActionTaken: Signal
```

Fires when Shield warned, restricted, kicked or banned a player: `function(player, action, reason, decidedBy) ... end`, `action` being `"warn"`, `"restrict"`, `"kick"` or `"ban"` and `decidedBy` the ladder's step (such as `"enforcement.steps[0]"`) or `"script"`. Nothing fires in a dry run or past the cap.

```lua
local Shield = game:GetService("ShieldService")
Shield.ActionTaken:Connect(function(player, action, reason, decidedBy)
	print(player.Name, action, reason, decidedBy)
end)
Shield.PlayerFlagged:Connect(function(player, reason, rule)
	if Shield:GetRiskScore(player) > 10 then
		Shield:Restrict(player, "Network", 60, "kept breaking " .. rule)
	end
end)
```

### Functions

#### AllowMovement

```luau
ShieldService:AllowMovement(player: Player, limits: { Speed: number?, Fly: boolean?, ThroughWalls: boolean? }, seconds: number): ()
```

Lets `player`'s character do more than its controller's limits for `seconds` (a jetpack, a dash, a ghost power): `limits` is a table of `Speed` (units a second), `Fly` and `ThroughWalls`, such as `{ Speed = 40, Fly = true }`. Kept as evidence; it never counts against them. The host's own player is never checked, so it needs none.

```lua
-- In a Script: a jetpack lets its wearer fly fast for 3 seconds.
local Shield = game:GetService("ShieldService")
local function onJetpack(player)
	Shield:AllowMovement(player, { Speed = 40, Fly = true }, 3)
end
game.SharedStorage.UseJetpack.OnServerEvent:Connect(onJetpack)
```

#### ExpectTeleport

```luau
ShieldService:ExpectTeleport(player: Player, seconds: number?): ()
```

Lets `player`'s character go further than a teleport once within `seconds` (5 if left out, at most 60): call it when the game teleports them on their device.

#### AllowGain

```luau
ShieldService:AllowGain(player: Player, currency: string, amount: number, seconds: number?): ()
```

Lets `player`'s balance in `currency` grow by `amount` beyond the policy's ledger rate within `seconds` (5 if left out): a purchase or a reward given at once. The currency must be one the game's `shield.json` ledger names.

#### ValidateHit

```luau
ShieldService:ValidateHit(shooter: Player, target: BasePart, hitPosition: Vector3, maxRange: number?): boolean
```

Whether a hit `shooter` claims on `target` (a part) at `hitPosition` stands: judged against where the target was as the shooter's device showed it, and within `maxRange` of their character if given. It pauses the script until the end of the frame. A refused hit flags the shooter and is kept as evidence.

#### Warn

```luau
ShieldService:Warn(player: Player, message: string): ()
```

Shows `message` (1 to 200 characters on one line) in `player`'s chat, as Shield.

#### Restrict

```luau
ShieldService:Restrict(player: Player, category: string, seconds: number, reason: string): ()
```

Refuses what `player`'s device sends in `category`, `"Movement"` (their character is held where the server has it) or `"Network"` (their NetworkEvents and NetworkFunctions), for `seconds` (1 to 86400), for `reason`.

#### Kick

```luau
ShieldService:Kick(player: Player, reason: string): ()
```

Takes `player` out of the game, telling them `reason` (1 to 500 characters), and keeps it as evidence. Unlike `Player:Kick`, it counts toward the policy's cap on actions a minute. Scripts only.

#### Ban

```luau
ShieldService:Ban(player: Player, reason: string, days: number?): ()
```

Bans `player` for `days` (at most 3650), or for good if left out, for `reason`, and takes them out. A player nothing proved (no key or Steam) is kicked instead, and a ban for good needs High-confidence evidence from two rules in the flag window, or it's a kick too: the same safeguards as the policy's ladder. The ban is kept in the server's ban file; only its console lifts it.

#### GetRiskScore

```luau
ShieldService:GetRiskScore(player: Player): number
```

`player`'s risk score: their flags weighted by severity and confidence, fading by half every 5 minutes; 0 for none. As the server last shared it (each frame something new was recorded, else every second).

#### GetEvidence

```luau
ShieldService:GetEvidence(player: Player): { { Rule: string, Category: string, Severity: string, Confidence: string, Reason: string, Outcome: string, Time: number } }
```

The newest security events about `player`, at most 20, newest first: `{ Rule, Category, Severity, Confidence, Reason, Outcome, Time }` each (`Time` in game seconds). A copy: changing it changes nothing Shield keeps.

#### IsRestricted

```luau
ShieldService:IsRestricted(player: Player, category: string): boolean
```

Whether `player` is restricted in `category` (`"Movement"` or `"Network"`) now.

