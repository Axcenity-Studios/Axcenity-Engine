---
date: 2026-12-24
history: Players in web pages join over WebSockets (browser plan W6); the web player's one-thread pipeline rule restored after a merge dropped it
pages: Roadmap/Known-Limitations
by: Claude
---
- **WebSockets for players in web pages** (`net` `websocket.rs`, `transport.rs`, `host_socket.rs`; `axcenity-server --websocket`, `axcenity-player --host --websocket`, the page's `?join=`): stage W6 of the browser plan. A host also listens on a TCP port for WebSockets, each binary message one renet packet (as Steam's), so web and desktop players share one game. Not encrypted by the engine: Shield counts them as unsecured, and `wss://` comes from a web server in front. The UDP socket now sends only its own (netcode's) connections' packets. Details: `docs/architecture/networking.md` ("Players in web pages").
- **The web player's start** (`render` `gpu.rs`): `ONE_AT_A_TIME` had lost its `wasm32` case in a merge (2026-12-23), so a web game crashed building its pipelines (`std::thread::scope` can't start threads in a page). Restored, with a compile-time check; `terrain::parallel_rows` also works in turn on one core.
