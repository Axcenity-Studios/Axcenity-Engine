---
description: "Asks the server and waits for the answer: a ClientScript's InvokeServer(...) pauses until the server's OnServerInvoke returns, and returns what it returned."
---

# NetworkFunction

```luau
Instance.new("NetworkFunction")
```

Asks the server and waits for the answer: a ClientScript's `InvokeServer(...)` pauses until the server's `OnServerInvoke` returns, and returns what it returned. An error there is raised in the ClientScript. Keep it in SharedStorage.

It also has every member of [Instance](Instance.md).

### Properties

#### InvokeTimeout

```luau
NetworkFunction.InvokeTimeout: number
```

How long a Script's `InvokeClient` waits for the player's answer, in seconds: 30 by default. Past it, or when the player leaves first, `InvokeClient` raises an error the Script can catch with `pcall`. 0 waits for ever.

#### OnServerInvoke

```luau
NetworkFunction.OnServerInvoke: (Player, ...any) -> ...any
```

The function that answers `InvokeServer`: `remote.OnServerInvoke = function(player, ...) return ... end`. Setting it replaces the one before; it can be set, not read. Questions asked before it's set wait for it. Scripts only.

```lua
game.SharedStorage.GetCoins.OnServerInvoke = function(player)
	return player:GetAttribute("Coins") or 0
end
```

#### OnClientInvoke

```luau
NetworkFunction.OnClientInvoke: (...any) -> ...any
```

The function that answers a Script's `InvokeClient`: `remote.OnClientInvoke = function(...) return ... end`. Setting it replaces the one before; it can be set, not read. Questions asked before it's set wait for it. ClientScripts only.

### Functions

#### InvokeServer

```luau
NetworkFunction:InvokeServer(...: any): ...any
```

Asks the server: pauses until its `OnServerInvoke` returns (it gets this player first, then the arguments), and returns what it returned. An error there is raised here, with the server script's line. ClientScripts only. ClientScripts only.

```lua
-- In a ClientScript: ask the server and wait for its answer.
local coins = game.SharedStorage.GetCoins:InvokeServer()
print("I have", coins, "coins")
```

#### InvokeClient

```luau
NetworkFunction:InvokeClient(player: Player, ...: any): ...any
```

Asks one player's device: pauses until its `OnClientInvoke` returns (it gets the arguments), and returns what it returned. An error there is raised here, with the ClientScript's line. A player who leaves first never answers, so the Script waits. Scripts only.

