# DatabaseService: lasting data shared by a game's servers

Roblox parity RP-02 ([../research/roblox-parity.md](../research/roblox-parity.md)), decision ADR-0061. SaveService ([saves.md](saves.md)) keeps one device's slots and one server's player files; `DatabaseService` is a game's data that outlives any server and that every server of the game shares: profiles, currencies, inventories, leaderboards.

## Scripts

`game:GetService("DatabaseService")` is for Scripts only (a ClientScript gets the side-only error, `sides.rs`). Each call pauses the script until the database answers (`InvokeServer`'s pattern: a Lua wrapper yields, `database::poll` resumes it in the next frame's step); the game goes on meanwhile.

| Call | Does |
|---|---|
| `GetStore(name)` | A `Store`: keys and values. |
| `store:Get(key)` | The value (or nil) and `{ Version, Updated }`. A damaged row is an error saying so, never nil. |
| `store:Set(key, value)` | Replaces the value; the new version. |
| `store:Update(key, function(value, info) return new end)` | Reads, calls, and writes naming the version it read; if another server wrote in between, it waits a random moment that grows with each try and reads and calls again (up to 10 times), so two servers in step stop colliding. Returning nil writes nothing. Updates of one key on one server take turns. |
| `store:Increment(key, by)` | Adds in one transaction (none counts as 0); the new number. |
| `store:Remove(key)` | Takes the value away; what it was. |
| `store:GetVersions(key, count)` | The last values (10 kept), newest first: `{ Value, Version, Updated }`. |
| `store:Lock(key, seconds)` / `Unlock(key)` | A lease on a key for this server (60 s unless given), such as a player's session: another server's `Lock` returns false and who holds it. Asking again renews it; a crashed server's lease runs out. |
| `GetRanking(name)` | A `Ranking`: `Set(key, score)`, `Get(key)`, `Remove(key)`, `GetTop(count, skip, ascending)` (at most 100, ties by key) as `{ Key, Score }`. |

A key is text, or a whole number such as a UserId (used as text), up to 200 bytes. A value is a table, text, number or boolean, as JSON (`http.rs` `to_json`: no Instances, functions or Vector3s), at most 4 MB.

## Where it's kept

`crates/store` (`axcenity-store`): `Backend` is the seam; `Sqlite` is the default. One file holds `records` (store, key, JSON text, version, updated), `history` (the last `KEEP_VERSIONS` values per key, removals as `null`), `leases` and `rankings`, in WAL mode with a 10 s busy wait, and every call is one `BEGIN IMMEDIATE` transaction, so server processes sharing the file never interleave a read and its write. A file made by a newer schema is refused, not changed. `Worker` runs a backend on its own thread: `submit` and `poll` never block a frame.

- **The file**: `store.sqlite3` in the game's save folder (`ScriptRuntime::set_save_folder`), so single-player games and editor Play get one too; `axcenity-server --store <file>` (or `AXC_STORE_PATH`) names one that several servers of the game share. Rooms of one server share it already (each room's runtime opens its own connection). SQLite shares a file between processes on one computer; servers on several computers need a backend that serves over the network (Postgres or the hub, RP-03), behind the same `Backend`.
- **No lost updates**: `Update` writes with `Expect::Version(read)`; a `Conflict` sends it round again. `Increment` is one transaction.
- **Crashes**: what was committed is there for the next process (WAL); a lease left by a crashed server runs out.

## Tests

`crates/store/src/tests.rs`: two servers (threads, each with its own connection to one file) adding 1 to 50 keys 2,500 times each end with exactly 5,000; increments from two servers; a stale version is refused with where it is now; history keeps 10 and versions count on past a removal; a damaged row is refused and reported; size and name limits; leases between two servers, renewal and expiry; ranking pages match a sort; the worker; a file it can't open; a killed process's commits survive. `crates/script/src/database_tests.rs`: tables and versions survive a restart; two servers' 40 concurrent `Increment`s and `Update`s each lose nothing; locks between two servers; rankings; mistakes are errors (functions, nil, incrementing text, `Update` without a function) and ClientScripts can't reach it; a damaged row is an error.
