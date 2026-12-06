# HubService: messages and presence between a game's servers

Roblox parity RP-03a ([../research/roblox-parity.md](../research/roblox-parity.md)), decision ADR-0062. `DatabaseService` ([database.md](database.md)) is what lasts; `HubService` is what servers tell each other now: a message on a topic ("the event starts", "kick this player everywhere"), and presence, a value every server sees that leaves with the server that set it (which server and room a player is in, a match's open seats). No cloud service: the game's own server process runs the hub.

## Scripts

`game:GetService("HubService")` is for Scripts only (a ClientScript gets the side-only error, `sides.rs`). Nothing waits for an answer: requests go to the hub at once, and what it sends back is taken in at the start of each frame (`hub_service::poll` from `Context::step`).

| Call | Does |
|---|---|
| `Publish(topic, data)` | Sends `data` to every server subscribed to `topic`, this one included. Fire and forget: a server off the hub just then doesn't get it. |
| `Subscribe(topic, function(data, info) end)` | Hears a topic; `info` has `From` (the sender's `ServerName`) and `Sent` (seconds since 1970). Returns a Connection. |
| `SetPresence(key, data, seconds?)` | Sets a key for every server, for `seconds` or until removed or this server stops. |
| `RemovePresence(key)` | Takes it away. |
| `GetPresence(key)` | The data (or nil) and `{ Server, Expires }`, from this server's copy, so it never waits. |
| `GetAllPresence()` | Every key with its data. |
| `PresenceChanged(key, data)` | Fires on each change; data nil when a key goes. |
| `ServerName`, `IsConnected` | This server's name (such as `eu-1/room-3`); whether the hub is reachable now. |

Data is anything `HttpService:JSONEncode` takes (`http.rs` `to_json`), at most 64 KB; topics and keys at most 100 bytes. A server may publish about 100 messages a second (a refill budget per server; more are refused with an error) and the hub holds at most 100,000 presence keys.

## The hub

`crates/hub` (`axcenity-hub`): `Hub` holds the connected servers (each with its topics and an outbox) and the presence map (key to data, setter and expiry). A presence change is sent to every server, and a server that joins gets every key first, so each server keeps a full copy and reads never wait. When a server leaves (it stops, its room closes, its connection drops) its keys go. `Hub::connect` joins a server in the same process over a channel; `Hub::listen` serves others over TCP; `HubClient::connect` joins one over TCP.

- **Where it runs**: every `axcenity-server` has a hub. Its rooms join it by themselves (named `<hub-name>/<room>`), so a multi-room server needs no flags. With `--hub <[address:]port>` (`AXC_HUB_PORT`) it also listens for other servers, and they join with `--hub-join <address:port>` (`AXC_HUB_JOIN`). Both need `--hub-secret` (`AXC_HUB_SECRET`, at least 12 characters, the same everywhere); `--hub-name` (`AXC_HUB_NAME`) names the server, `server-<port>` by default. The egg has a variable for each. Single-player games and editor Play get no hub: Publish reaches only the game itself.
- **The wire**: JSON lines. A server's first line is `{"secret", "name"}` (compared in constant time; a wrong one closes the connection), then requests (`{"op": "publish" | "subscribe" | "unsubscribe" | "set_presence" | "remove_presence"}`); the hub sends events (`{"event": "message" | "presence"}`). A line over about 132 KB closes the connection. The secret proves a server belongs to the game; the connection isn't encrypted, so run it on a private network or a tunnel (the same as RCON).
- **Losing the hub**: the client tries again every 2 s. While it's away every key it knew goes (`PresenceChanged` with nil), and messages published meanwhile are lost. On reconnecting it subscribes again and sets its own keys again (with the time they had left), and the hub sends every key. A server that doesn't read what the hub writes for 5 s is dropped; a server's frame waits at most 200 ms writing to a hub that doesn't read before it drops the connection.
- **Not yet**: a hub that outlives the server running it (another server takes over).

## Memory store (RP-03b)

`HubService:GetSortedMap(name)` and `HubService:GetQueue(name, hiddenSeconds?)` are kept in the hub's memory (`hub/src/memory.rs`), shared by every server and gone when the hub's server stops: for what changes fast and needn't last (a server list, a live leaderboard, a matchmaking queue). Each call pauses the script until the hub answers (`hub_memory.rs`, the same Lua-yields pattern as `DatabaseService`): a `Request::Call { id, call }` goes to the hub, and its `Event::Reply { id, answer }` resumes the script in the next frame's `hub_service::poll`. A call to a hub that can't be reached now is an error at once; one in flight when the connection is lost (`Event::Lost`) or unanswered after 10 s is an error.

| Call | Does |
|---|---|
| `map:Get(key)` | The value and sort key, or nil. |
| `map:Set(key, value, seconds, sortKey?)` | Writes it for `seconds` (at most 30 days). |
| `map:Update(key, function(value, sortKey) return new, newSortKey end, seconds)` | Reads the version, calls, and writes only if the version is unchanged (`expect`); else again after a random, growing wait, up to 10 times. Updates of one key on one server take turns. |
| `map:Remove(key)` | Whether it was there. |
| `map:GetRange("Ascending" or "Descending", count, after?)` | Up to 200 `{ Key, Value, SortKey }` in order: no sort key first, then numbers, then text, by key among equals; `after` (the last item of a page) for the next. |
| `queue:Add(value, seconds, priority?)` | Higher priority first, then oldest. |
| `queue:Read(count, waitSeconds?)` | Up to 100 values not hidden, and a read ID; they're hidden for the queue's time (30 s unless given, at most an hour). With `waitSeconds` it asks again every 0.25 s until something comes. |
| `queue:Remove(readId)` | Removes what the read took while its hidden time lasts; after that they're back for others. |

The hub keeps at most 1,000,000 items and 512 MB of values; items run out by a heap of expiry times, so nothing scans the store.

## Tests

`crates/hub/src/memory_tests.rs`: map order and pages both ways, a write naming an old version refused with the current one, items that run out (a rewrite keeps its new time), queue priority, hiding and giving back, the limits, and a call answered over TCP under its ID. `crates/script/src/hub_memory_tests.rs`: two servers share a map and read it in pages; 40 `Update`s from two servers at once end at 40; a queue hands each item to one reader, takes back what isn't removed, and `Read` waits; mistakes are errors at the script's line; a hub that can't be reached is an error, not a hang. `crates/hub/src/tests.rs`: topics between servers in one process; three servers over TCP each hear the others in under 500 ms; presence goes with a server that dies or runs out, and a joining server gets every key; a wrong or short secret is refused; size limits and the publish budget (a flood of 300 gets about 100 through). `crates/script/src/hub_service_tests.rs`: two runtimes on one hub exchange a message with `From` and `Sent`; presence, `PresenceChanged`, errors and keys leaving with their server; a ClientScript is refused. `crates/server`: the hub flags and their variables (`main.rs` tests), and a server's rooms joining its hub under their own names (`rooms_tests.rs`).
