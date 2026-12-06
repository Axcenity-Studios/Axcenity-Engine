---
description: "A game's servers talking to each other, from game:GetService(\"HubService\") (Scripts only): messages on topics, and presence, values every server sees (such as which server a player is on)."
---

# HubService

A game's servers talking to each other, from `game:GetService("HubService")` (Scripts only): messages on topics, and presence, values every server sees (such as which server a player is on). It goes through the game's hub: a server's rooms share their server's own, and servers on other computers share one when one runs it (`axcenity-server --hub`) and the others join it (`--hub-join`), all with the same `--hub-secret`. Sending never waits; what other servers send arrives at the start of a frame. Data is anything `HttpService:JSONEncode` takes, at most 64 KB; a server may publish about 100 messages a second.

### Properties

#### PresenceChanged

```luau
HubService.PresenceChanged: Signal
```

Fires when a presence key is set, changed or goes (data nil): `function(key, data) ... end`. A key goes when it's removed, its time runs out or the server that set it stops. When the hub can't be reached every key this server knew goes; they come back when it's reached again.

#### ServerName

```luau
HubService.ServerName: string
```

This server's name to the others, such as `"eu-1/room-3"` (`--hub-name`, then the room).

#### IsConnected

```luau
HubService.IsConnected: boolean
```

Whether the hub can be reached now. While it can't, published messages are lost; subscriptions and this server's presence are sent again when it can.

### Functions

#### Publish

```luau
HubService:Publish(topic: string, data: any): ()
```

Sends `data` to every server subscribed to `topic`, this one included. Nothing waits for it, and a server that isn't on the hub just then doesn't get it: keep what must last in `DatabaseService`.

#### Subscribe

```luau
HubService:Subscribe(topic: string, handler: (any, { From: string, Sent: number }) -> ()): Connection
```

Calls `handler` with each message on `topic`: `function(data, info) ... end`, `info` having `From` (the sender's ServerName) and `Sent` (seconds since 1970). Returns a Connection; `Disconnect` it to stop.

#### SetPresence

```luau
HubService:SetPresence(key: string, data: any, seconds: number?): ()
```

Sets the presence `key` to `data` for every server, for `seconds` (until removed or this server stops, if left out). Setting it again changes it and renews the time.

#### RemovePresence

```luau
HubService:RemovePresence(key: string): ()
```

Takes the presence `key` away for every server.

#### GetPresence

```luau
HubService:GetPresence(key: string): (any, { Server: string, Expires: number? }?)
```

The presence `key`'s data, or nil, and a table with `Server` (who set it) and `Expires` (seconds since 1970, or nil). Read from this server's copy, so it never waits.

#### GetAllPresence

```luau
HubService:GetAllPresence(): { [string]: any }
```

Every presence key this server knows, with its data.

#### GetSortedMap

```luau
HubService:GetSortedMap(name: string): SortedMap
```

The hub's sorted map named `name`, shared by every server of the game: keys with values that stay for a while (at most 30 days), read back in sort key order. For what changes fast and needn't last, such as a server list or a live leaderboard; what must last goes in `DatabaseService`.

#### GetQueue

```luau
HubService:GetQueue(name: string, hiddenSeconds: number?): Queue
```

The hub's queue named `name`, shared by every server of the game, such as players waiting for a match. A `Read` hides what it took from other readers for `hiddenSeconds` (30 unless given, at most 3600); remove it with the read ID once it's handled, or it comes back.

