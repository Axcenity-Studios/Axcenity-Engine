# Server HTTP requests: `HttpService:Request`, `Get`, `Post`

Roblox parity RP-05 ([../research/roblox-parity.md](../research/roblox-parity.md)), decision ADR-0063. A game's server Scripts can call webhooks (a Discord channel, an analytics service) and the developer's own back end. A request from a game server is a way into the network the server runs in (server-side request forgery) and a way out for its data, so every request is checked against the game's allowlist, after DNS against private addresses, and against caps. Each one is kept in Shield's evidence.

## Scripts

`HttpService` keeps `JSONEncode`, `JSONDecode` and `GenerateGUID` on both sides. `Request`, `Get` and `Post` work only in Scripts (`sides.rs` `HttpService:Request`: a ClientScript gets the side-only error), and only on a dedicated server. The player and the editor's Play give the script an error that names the dedicated server, because they make no HTTP requests.

| Call | Does |
|---|---|
| `Request({ Url, Method, Headers, Body })` | Method GET (default), HEAD, POST, PUT, PATCH or DELETE. Returns `{ Success, StatusCode, StatusMessage, Headers, Body }`. A status outside 2xx is an answer, not an error; header names are lower case. |
| `Get(url, headers?)` | The body. A status outside 2xx is an error. |
| `Post(url, body, contentType?, headers?)` | `body` is text (`JSONEncode` a table first), with `Content-Type: application/json` unless another is given. Returns the body; a status outside 2xx is an error. |

Each call pauses the script until the answer comes (`script/src/http_out.rs`: the Lua yields, `http_out::poll` in `Context::step` resumes it). A request the allowlist or a cap refuses is an error at once; one that fails (DNS, connection, timeout, a private address, an answer over the cap) is an error when it does.

## The allowlist

`multiplayer.http_allow` in `axcenity.json` is a list of hosts. It is edited in Settings > This project > Multiplayer and Steam, one host per line, and checked by `axcenity_fetch::Rules::parse`. An empty list allows nothing.

- `api.example.com` allows HTTPS to that host on port 443.
- `*.example.com` allows its subdomains, but not `example.com` itself.
- `api.example.com:8443` allows another port.
- `http://api.example.com` allows plain HTTP to that host as well.
- `192.168.1.20:8080` allows an IP address. This is the only way to reach a private address.

These are refused when the list is read: paths, user names, a lone `*`, `*.com`, a `*` anywhere but first, and ports 0 or above 65535. The server refuses to start if its game's list doesn't read. It logs the list at start ("Scripts may send HTTP requests to: ...").

## Checks on every request

`crates/fetch` (`axcenity-fetch`) does the checking. The server gives each room's runtime a `FetchBackend` (`server/src/http_out.rs`), whose worker threads start at the first request.

1. **Before it goes** (`Rules::check`):
   - The URL starts with `https://`, or `http://` when the list allows it for that host.
   - It has no user name or password, no spaces or control characters, and is at most 8 KB.
   - Its host and port are allowed.
   - The method is one of the six. GET and HEAD carry no body.
   - The body is at most 1 MB.
   - At most 32 headers, 8 KB in all, with token names and no line breaks in values.
   - A script may not set `Host`, `Content-Length`, `Transfer-Encoding`, `Connection`, `Keep-Alive`, `Upgrade`, `TE`, `Trailer`, `Expect`, `User-Agent`, `Forwarded`, `X-Forwarded-*`, `X-Real-IP` or any `Proxy-*` header.
   - At most 16 requests in flight and 500 a minute, per room's runtime.
2. **After DNS** (`GuardedResolver`, a `ureq` resolver):
   - Every address the name resolves to must be public (`is_public`).
   - Refused ranges:
     - IPv4: this network, private, loopback, carrier NAT, link-local (cloud metadata at 169.254.169.254), benchmarking, documentation, multicast and reserved ranges.
     - IPv6: loopback, unique local, link-local, site-local, multicast, documentation, and the 2001::/23 special block.
     - IPv6 forms that carry an IPv4 address (mapped, compatible, NAT64, 6to4) are judged by that IPv4 address.
   - The only exception is a URL whose host is an IP address that the list names.
   - The connection goes to the addresses checked here, so a name can't answer once with a public address and then with a private one (DNS rebinding).
3. **The request itself**:
   - It uses no proxy, even when the environment sets one.
   - No redirect is followed: a 3xx comes back to the script.
   - `User-Agent` is `Axcenity-Server/<version>`.
   - 10 seconds for the whole request.
   - An answer over 4 MB is an error. The answer's headers are capped at 64 KB.

## The log

Each request, made or refused, goes to `ScriptRuntime::take_http_log`. Each frame, `Network::record_script_http` (in `send`) keeps it as Shield evidence under `shield.script.http` (Network, Info, outcome Allowed or Rejected). The log line is "HTTP GET https://host/path: 200 OK (n bytes, m ms)": info when the request went, warning when it was refused. The URL is kept without its query or fragment, which often carry keys.

## Security review (2026-12-06)

| Threat | What stops it | Test |
|---|---|---|
| A Script reaching the server's own services or LAN (SSRF) | Allowlist; names never resolve to private addresses; IPv4-in-IPv6 forms judged by the IPv4 | `fetch` `a_name_that_resolves_to_this_machine_is_refused`, `only_public_addresses_are_public`; server `tests/http_requests.rs` |
| Cloud metadata (169.254.169.254) | Link-local refused, by name or by IP unless listed | `only_public_addresses_are_public`, `http_out_tests` (refused and logged) |
| DNS rebinding | One resolution, checked, used for the connection | `GuardedResolver` (by construction) |
| Redirect to an internal address | Redirects aren't followed | `a_redirect_comes_back_to_the_script_and_is_never_followed` |
| Allowlist confusion (`api.example.com.evil.com`, `evil.com/api.example.com`, `user@host`, wildcard tricks) | Exact host match; a wildcard covers only a subdomain boundary; user info refused | `the_allowlist_lets_through_only_what_it_names` |
| Header injection (CRLF), host override, request smuggling | Token names, no line breaks, forbidden transport headers | `bad_requests_and_too_many_are_refused_before_they_go` |
| A player's device making requests | Scripts only; the player and Play have no backend | `http_out_tests` |
| A server tied up or out of memory | 10 s timeout, 1 MB out, 4 MB in, 16 in flight, 500 a minute, worker threads (never the frame) | `an_answer_over_the_cap_is_an_error`, `bad_requests_and_too_many_are_refused_before_they_go` |
| Keys leaking into logs | Query and fragment cut from the logged URL | `http_out_tests`, server test |
| A proxy in the environment bypassing the checks | `proxy(None)` | By construction |

Left as known limits:
- The allowlist is the game developer's. A host on it may still be the developer's own mistake, such as an open redirector, which this can't judge.
- Answers aren't size-checked before they're decompressed, because the client asks for no compression.
- Plain `http://` is allowed when the list says so, and its traffic can be read on the way.

## Tests

- `crates/fetch/src/tests.rs`: the allowlist matrix, public and private addresses, an allowed request answered with its headers and body, a name that resolves to this machine refused before it's reached, a redirect not followed, an answer over the cap, malformed or forbidden requests, and the in-flight and per-minute caps.
- `crates/script/src/http_out_tests.rs`: `Get`, `Post` and `Request` over a stand-in backend; refusals are errors and are logged without the query; without a backend, and in a ClientScript, there are no requests.
- `crates/server/tests/http_requests.rs`: a real server with an allowlist. A server Script reaches a back end by its listed IP, is refused by name (private) and for an unlisted host, and all three are in the Shield evidence without the query's key.
