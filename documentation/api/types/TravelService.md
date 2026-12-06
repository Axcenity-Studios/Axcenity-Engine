---
description: "Sends players to another room of a multi-room server or to another server, from game:GetService(\"TravelService\") in a Script (a ClientScript gets an error: a device never moves itself; on a server with rooms, a device that asks to change room by itself is refused unless the server runs with --players-change-rooms)."
---

# TravelService

Sends players to another room of a multi-room server or to another server, from `game:GetService("TravelService")` in a Script (a ClientScript gets an error: a device never moves itself; on a server with rooms, a device that asks to change room by itself is refused unless the server runs with `--players-change-rooms`). Moves are made at the end of the frame; one that can't be made fires `MoveFailed` and the player stays. Data for another server goes through `DatabaseService`, which a game's servers share: save it under the player's UserId before `SendToServer`, and read it in `PlayerAdded` there.

### Properties

#### MoveFailed

```luau
TravelService.MoveFailed: Signal
```

Fires when a move a Script asked for can't be made: `function(player, reason) ... end`, such as `"The server is full."`, `"That room isn't open."` or that this server has no rooms. The player stays where they are.

### Functions

#### MoveToRoom

```luau
TravelService:MoveToRoom(player: Player, room: string?, data: any?): ()
```

Moves `player` to another room of this multi-room server on the same connection: the room with the ID `room`, `"new"` for a new one, or any room with a seat (nil or `"any"`). `data` (anything `HttpService:JSONEncode` takes, at most 64 KB as JSON) goes with them to that room's `GetArrivalData`; it never passes through their device, so it can be trusted.

#### SendToServer

```luau
TravelService:SendToServer(player: Player, link: string): ()
```

Sends `player` to another server by its join link (`axcenity://join/host:port#fingerprint`, or `host:port`): their device leaves and joins there with a token of its own, so that server checks the game as usual.

#### GetArrivalData

```luau
TravelService:GetArrivalData(player: Player): any
```

What the room `player` was moved from gave `MoveToRoom` as data, or nil (they joined, or came without data). It's there when `Players.PlayerAdded` fires.

