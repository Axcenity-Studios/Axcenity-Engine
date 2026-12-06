---
description: "JSON and GUIDs, from game:GetService(\"HttpService\"), on both sides; and in Scripts on a dedicated server, HTTP requests to the hosts the game's allowlist names (multiplayer.http_allow in axcenity.json, or Settings > This project > Multiplayer and Steam)."
---

# HttpService

JSON and GUIDs, from `game:GetService("HttpService")`, on both sides; and in Scripts on a dedicated server, HTTP requests to the hosts the game's allowlist names (`multiplayer.http_allow` in `axcenity.json`, or Settings > This project > Multiplayer and Steam). A host's name never reaches a private address (this computer, the local network); list a server on your own network by its IP address. Requests take at most 10 seconds, send at most 1 MB and get back at most 4 MB, 16 at once and 500 a minute; redirects aren't followed. Each pauses the script until it's answered, and each is kept in the server's Shield evidence (without the URL's query).

### Functions

#### JSONEncode

```luau
HttpService:JSONEncode(value: any): string
```

`value` as JSON text. A table with keys 1, 2, 3 (or none) becomes an array; one with text keys an object. Numbers, strings, booleans and nil can go in; anything else, or a table inside itself, is an error.

```lua
local HttpService = game:GetService("HttpService")
local text = HttpService:JSONEncode({ level = 3, coins = { 1, 2, 3 } })
local back = HttpService:JSONDecode(text)
print(text, back.level)
```

#### JSONDecode

```luau
HttpService:JSONDecode(json: string): any
```

The value JSON text holds: arrays and objects become tables, `null` nil. Text that isn't JSON is an error saying the line and column of the mistake.

#### GenerateGUID

```luau
HttpService:GenerateGUID(wrapInCurlyBraces: boolean?): string
```

A new random ID such as `"{0F8FAD5B-D9CB-469F-A165-70867728950E}"`; `false` leaves the braces off.

#### Request

```luau
HttpService:Request(options: { Url: string, Method: string?, Headers: { [string]: string }?, Body: string? }): { Success: boolean, StatusCode: number, StatusMessage: string, Headers: { [string]: string }, Body: string }
```

Sends an HTTP request (Scripts on a dedicated server only): `Url`, `Method` (GET, HEAD, POST, PUT, PATCH or DELETE; GET if left out), `Headers` (a table of names and values) and `Body` (text). Returns `Success` (a 2xx status), `StatusCode`, `StatusMessage`, `Headers` (names in lower case) and `Body`; a status that isn't 2xx is an answer, not an error. A request the allowlist or a cap refuses, or that fails, is an error.

#### Get

```luau
HttpService:Get(url: string, headers: { [string]: string }?): string
```

The body of a GET request to `url` (Scripts on a dedicated server only); a status that isn't 2xx is an error.

#### Post

```luau
HttpService:Post(url: string, body: string, contentType: string?, headers: { [string]: string }?): string
```

POSTs `body` (text: `JSONEncode` a table first) to `url` with `contentType` (`application/json` unless given) and returns the answer's body (Scripts on a dedicated server only); a status that isn't 2xx is an error.

