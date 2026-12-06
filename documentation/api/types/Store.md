---
description: "Keys and values that last, from DatabaseService:GetStore."
---

# Store

Keys and values that last, from `DatabaseService:GetStore`. A key is text (or a whole number such as a UserId, used as text). A value is a table, text, number or boolean (as JSON: no Instances, functions or Vector3s), at most 4 MB. Every change gives the key a new version, and the last 10 values are kept.

### Functions

#### Get

```luau
Store:Get(key: string | number): (any, { Version: number, Updated: number }?)
```

The key's value, or nil, and a table with its `Version` and `Updated` (seconds since 1970). A value that can't be read (damaged) is an error saying so, never nil.

#### Set

```luau
Store:Set(key: string | number, value: any): number
```

Replaces the key's value, whatever another server wrote meanwhile; its new version. To change a value from what it is, use `Update`.

#### Update

```luau
Store:Update(key: string | number, change: (any, { Version: number, Updated: number }?) -> any): (any, number?)
```

Calls `change` with the key's value (or nil) and its info, and writes what it returns; if another server wrote in between, reads and calls again, so no update is lost. Returning nil leaves the value as it is. Returns the new value and version. Updates of one key on one server take turns.

#### Increment

```luau
Store:Increment(key: string | number, by: number?): number
```

Adds `by` (1 unless given) to the number under the key (none counts as 0) in one step that no other server can split, and returns the new number. A key holding something else is an error.

#### Remove

```luau
Store:Remove(key: string | number): any
```

Takes the key's value away and returns what it was (nil if none). The removal is kept among its versions.

#### GetVersions

```luau
Store:GetVersions(key: string | number, count: number?): { { Value: any, Version: number, Updated: number } }
```

The key's last values, newest first (at most `count`, 10 unless given): tables with `Value`, `Version` and `Updated`. A removal is a version with a nil `Value`.

#### Lock

```luau
Store:Lock(key: string | number, seconds: number?): (boolean, string?)
```

Holds the key for this server for `seconds` (60 unless given), such as a player's session, so another server's `Lock` says it's taken. Asking again renews it. Returns true, or false and who holds it. A crashed server's lock runs out by itself.

#### Unlock

```luau
Store:Unlock(key: string | number): boolean
```

Lets go of the key if this server holds it; whether it did.

