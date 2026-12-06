---
description: "A game's lasting data, shared by every server of the game, from game:GetService(\"DatabaseService\") (Scripts only)."
---

# DatabaseService

A game's lasting data, shared by every server of the game, from `game:GetService("DatabaseService")` (Scripts only). It is kept in a database file (`store.sqlite3` in the game's save folder, or the server's `--store` file), so it outlives a server and servers on one computer share it. Each call pauses the script until the database answers; the game goes on meanwhile.

### Functions

#### GetStore

```luau
DatabaseService:GetStore(name: string): Store
```

The store named `name`: keys and values (tables, text, numbers and booleans), each key versioned. Such as `GetStore("Profiles")`.

#### GetRanking

```luau
DatabaseService:GetRanking(name: string): Ranking
```

The ranking named `name`: a number for each key, read back in order, for leaderboards.

