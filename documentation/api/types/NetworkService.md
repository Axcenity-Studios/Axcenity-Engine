---
description: "Hosting and joining games, from game:GetService(\"NetworkService\"), so a menu can do them."
---

# NetworkService

Hosting and joining games, from `game:GetService("NetworkService")`, so a menu can do them. Players who join appear in `Players` on every device (the worlds aren't shared yet). Both sides have it; in the editor's Play, Host and Join fail and FindLanGames finds nothing.

### Properties

#### IsHost

```luau
NetworkService.IsHost: boolean
```

True while this device is hosting a multiplayer game. Read-only.

#### IsConnected

```luau
NetworkService.IsConnected: boolean
```

True while this device is hosting or joined to a multiplayer game. Read-only.

#### SteamRunning

```luau
NetworkService.SteamRunning: boolean
```

True when the game runs on Steam: the project names a Steam App ID and Steam started. Then Host hosts on Steam, friends join from Steam (an invite or Join Game) and InviteFriends opens Steam's invite dialog. Read-only.

#### ConnectionFailed

```luau
NetworkService.ConnectionFailed: Signal
```

Fires with why when hosting or joining fails, a join is refused (such as a version mismatch, a wrong password or a full game) or the connection is lost: `function(reason) ... end`.

#### JoinInfoChanged

```luau
NetworkService.JoinInfoChanged: Signal
```

Fires when what GetJoinInfo returns changed: hosting started or stopped, the router forwarded the port, or the relay gave a join code (these arrive a moment after Host).

### Functions

#### Host

```luau
NetworkService:Host(port: number?, password: string?): ()
```

Hosts the game on this device on UDP `port` (47800 if left out), for at most `Players.MaxPlayers` players; with a `password`, only players who give it can join. ConnectionFailed fires if the port is taken.

```lua
local network = game:GetService("NetworkService")
network:Host(47800, "secret")
```

#### Join

```luau
NetworkService:Join(address: string, password: string?): ()
```

Joins the game hosted at `address`, such as `NetworkService:Join("192.168.1.20:47800")`, with its `password` if it has one. Also takes a join link, a relay code, `steam:<SteamID64>` (a host on Steam) and `steam-lobby:<id>` (a Steam lobby, checked to be this game and version before joining its host). The player on this device may be renamed (a second `Player` is `Player2`). ConnectionFailed fires with why if it fails or is refused.

#### FindLanGames

```luau
NetworkService:FindLanGames(): { { Name: string, Version: string, Address: string, Players: number, MaxPlayers: number, HasPassword: boolean } }
```

Asks the local network for hosts of this game, waits about a second (it pauses the script), and returns what answered: `{ Name, Version, Address, Players, MaxPlayers, HasPassword }` each, `Address` ready for Join.

#### GetJoinInfo

```luau
NetworkService:GetJoinInfo(): { Address: string?, PublicAddress: string?, Link: string?, Code: string? }
```

While hosting, what other players join with, for a menu to show or copy: `Address` (this computer's network address and port, for players on the same network), `PublicAddress` (the address the router forwards to the game, once it has), `Link` (the join link of a secured game: through the relay when there's a code, else the public address, else the network address; on Steam, `steam-lobby:<id>` once its lobby is made, else `steam:<SteamID64>`) and `Code` (the relay's join code, such as "K7Q-M2P"). Each is nil when it doesn't apply, and all are while not hosting. Any of them goes to Join.

#### Disconnect

```luau
NetworkService:Disconnect(): ()
```

Leaves the game joined, or stops hosting; the other players leave `Players`.

#### InviteFriends

```luau
NetworkService:InviteFriends(): ()
```

On Steam (SteamRunning), opens Steam's overlay to invite friends to the game this device hosts or joined; a friend who accepts joins it, starting the game if it isn't running. Off Steam, or with no game, it does nothing and warns.

