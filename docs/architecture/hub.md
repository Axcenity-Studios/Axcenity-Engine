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
- **Not yet**: a shared memory store (sorted maps, queues, RP-03b) and a hub that outlives the server running it (another server takes over).

## Tests

`crates/hub/src/tests.rs`: topics between servers in one process; three servers over TCP each hear the others in under 500 ms; presence goes with a server that dies or runs out, and a joining server gets every key; a wrong or short secret is refused; size limits and the publish budget (a flood of 300 gets about 100 through). `crates/script/src/hub_service_tests.rs`: two runtimes on one hub exchange a message with `From` and `Sent`; presence, `PresenceChanged`, errors and keys leaving with their server; a ClientScript is refused. `crates/server`: the hub flags and their variables (`main.rs` tests), and a server's rooms joining its hub under their own names (`rooms_tests.rs`).
