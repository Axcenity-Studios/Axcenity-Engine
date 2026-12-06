# `hub`

- A game's servers talking to each other (Roblox parity RP-03, `HubService`): messages on topics and presence, and the memory store (`memory.rs`: sorted maps and queues, answered by `Event::Reply`). `Hub` is the hub; `Hub::connect` gives a room in the same process a client, `Hub::listen` takes other servers over TCP (JSON lines, a shared secret), and `HubClient::connect` is their side, reconnecting by itself. Topic `docs/architecture/hub.md`.
- std threads and `serde_json` only. Every request is checked twice: `check` on the client (a Script's error) and again in the hub (a remote server isn't trusted).
