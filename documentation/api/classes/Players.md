---
description: "The service with a Player for everyone in the game."
---

# Players

```luau
game.Players
```

The service with a Player for everyone in the game.

It also has every member of [Instance](Instance.md).

### Properties

#### CharacterAutoLoads

```luau
Players.CharacterAutoLoads: boolean
```

If true, each player gets a character as they join (unless one is already in the World, which becomes theirs) and a new one RespawnTime seconds after their character's Avatar dies. If false, characters come only from `LoadCharacter`.

#### RespawnTime

```luau
Players.RespawnTime: number
```

Seconds between a character's Avatar dying and its player getting a new character, while CharacterAutoLoads is on.

#### FallOutHeight

```luau
Players.FallOutHeight: number
```

The world height a character falls out of the world below: once every part of a Model with a Health is lower than this (or lower than 100 under the bottom of the lowest Terrain, if that's further down), its Health goes to 0, so a player's character respawns on a SpawnPoint after RespawnTime. -500 by default.

#### LeaderboardEnabled

```luau
Players.LeaderboardEnabled: boolean
```

If false, the default leaderboard isn't drawn, for a game that makes its own. It shows each Player's `scoreboard` Folder of Value objects (a `leaderstats` Folder, its old name, works too), top right, and Tab shows and hides it.

#### MaxPlayers

```luau
Players.MaxPlayers: number
```

How many players a hosted game takes, the host's own player among them. A player who joins a full game is refused, and their `NetworkService.ConnectionFailed` says the game is full.

#### CharacterAuthority

```luau
Players.CharacterAuthority: string
```

Who moves players' characters in a hosted game. "Client" (the default): each device moves its own player's character at once and the server checks it. "Server": the server moves them from the keys players' devices send, and each device predicts its own character and is corrected when the server disagrees, so a modified client can't move it where the game wouldn't.

#### LocalPlayer

```luau
Players.LocalPlayer: Player
```

The player on this device. ClientScripts only.

```lua
-- In a ClientScript: the player on this device.
local player = game:GetService("Players").LocalPlayer
print("Hello,", player.DisplayName)
```

### Events

#### PlayerAdded

```luau
Players.PlayerAdded: Signal
```

Fires with the Player when someone joins, after they're put on a team and before their first character spawns.

```lua
local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	print(player.DisplayName, "joined")
end)
```

#### PlayerRemoving

```luau
Players.PlayerRemoving: Signal
```

Fires with the Player when someone leaves a hosted game, just before their Player (and character) are destroyed.

```lua
local Players = game:GetService("Players")
Players.PlayerRemoving:Connect(function(player)
	print(player.Name, "left the game")
end)
```

#### PlayerFlagged

```luau
Players.PlayerFlagged: Signal
```

Scripts only: fires with the Player and why (a string) when the server catches what their device sent breaking a rule, such as sending far more than a game client does or tables nested too deep. At most once a second for each reason. The server kicks a player flagged too often in a minute on its own (`axcenity-server --kick-flags`); a script may kick sooner or note it. `ShieldService.PlayerFlagged` fires too, with the rule's name.

### Functions

#### GetPlayers

```luau
Players:GetPlayers(): {Player}
```

Every Player in the game.

```lua
local Players = game:GetService("Players")
for _, player in Players:GetPlayers() do
	print(player.Name)
end
```

#### GetPlayerFromCharacter

```luau
Players:GetPlayerFromCharacter(character: Instance?): Player?
```

The Player whose Character is `character`, or nil if none matches.

#### CreateAvatarFromLook

```luau
Players:CreateAvatarFromLook(description: AvatarLook): Model
```

A new character that looks like `description`, for an NPC or a preview: a copy of the game's StarterCharacter with the description applied. Its Parent is nil: name it, place it and put it in the World. An error if the game has no StarterCharacter (PlayerSetup's StarterCharacter names no prefab) or the description can't be applied.

```lua
local description = Instance.new("AvatarLook")
description:SetItem("hair", "axcenity/hair-long")
description:RemoveItem("outerwear")
local guard = game:GetService("Players"):CreateAvatarFromLook(description)
guard.Name = "Guard"
guard:PivotTo(world.GuardPost.Transform)
guard.Parent = world
```

