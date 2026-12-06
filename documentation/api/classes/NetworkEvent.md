---
description: "Carries messages between Scripts and ClientScripts."
---

# NetworkEvent

```luau
Instance.new("NetworkEvent")
```

Carries messages between Scripts and ClientScripts. Keep it in SharedStorage.

It also has every member of [Instance](Instance.md).

### Properties

#### Unreliable

```luau
NetworkEvent.Unreliable: boolean
```

Off (the default), every firing arrives, in order. On, each firing between devices goes on its own as soon as it's sent: some may be lost and they may arrive out of order, but they never wait behind other messages, which suits things sent many times a second, such as where a player aims. Arguments may take at most 900 bytes; firing more is an error. On one device (single player, or Play without clients) nothing is lost.

### Events

#### OnServerEvent

```luau
NetworkEvent.OnServerEvent: Signal
```

Fires when a ClientScript calls `FireServer`. The handler gets the Player who sent it, then the arguments: `function(player, ...) ... end`. Scripts only.

```lua
local shout = game.SharedStorage.Shout
shout.OnServerEvent:Connect(function(player, message)
	print(player.Name, "says", message)
end)
```

#### OnClientEvent

```luau
NetworkEvent.OnClientEvent: Signal
```

Fires when a Script calls `FireClient` or `FireAllClients`. The handler gets the arguments. ClientScripts only.

```lua
-- In a ClientScript.
game.SharedStorage.ShowMessage.OnClientEvent:Connect(function(text)
	print("The server says:", text)
end)
```

### Functions

#### FireServer

```luau
NetworkEvent:FireServer(...: any): ()
```

Sends the arguments to the server, where `OnServerEvent` fires with this player first. ClientScripts only.

```lua
-- In a ClientScript
local shout = game.SharedStorage.Shout
shout:FireServer("Hello")
```

#### FireClient

```luau
NetworkEvent:FireClient(player: Player, ...: any): ()
```

Sends the arguments to one player, where `OnClientEvent` fires. Scripts only.

```lua
-- On the server: tell one player's device to show a message.
local message = game.SharedStorage.ShowMessage
game:GetService("Players").PlayerAdded:Connect(function(player)
	message:FireClient(player, "Welcome!")
end)
```

#### FireAllClients

```luau
NetworkEvent:FireAllClients(...: any): ()
```

Sends the arguments to every player, where `OnClientEvent` fires. Scripts only.

