# `fetch`

- Server scripts' outbound HTTP (Roblox parity RP-05, `HttpService:Request`): `Rules` (the game's allowlist, `multiplayer.http_allow` in `axcenity.json`), `Fetcher` (worker threads, `submit`/`poll`, never blocks a frame). Topic `docs/architecture/http.md`.
- Security first (it's an SSRF path): every address is checked after DNS by `GuardedResolver`, so a hostname can't reach a private address; no proxy, no redirects followed, caps on time, size, headers, requests in flight and per minute. A new knob that loosens any of these needs a security review.
