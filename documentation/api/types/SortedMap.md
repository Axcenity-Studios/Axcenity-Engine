---
description: "Keys and values in the hub's memory, from HubService:GetSortedMap, that every server of the game shares."
---

# SortedMap

Keys and values in the hub's memory, from `HubService:GetSortedMap`, that every server of the game shares. Each item stays for the seconds it was written with (at most 30 days) and has an optional sort key, a number or text: items are read back with no sort key first, then numbers, then text, and by key among equals. A value is anything `HttpService:JSONEncode` takes, at most 64 KB. Each call pauses the script until the hub answers (an error after 10 seconds, or at once if the hub can't be reached).

### Functions

#### Get

```luau
SortedMap:Get(key: string): (any, (number | string)?)
```

The key's value and sort key, or nil.

#### Set

```luau
SortedMap:Set(key: string, value: any, seconds: number, sortKey: (number | string)?): ()
```

Writes the key's value for `seconds`, whatever another server wrote meanwhile, with `sortKey` (none if left out). To change a value from what it is, use `Update`.

#### Update

```luau
SortedMap:Update(key: string, change: (any, (number | string)?) -> (any, (number | string)?), seconds: number): (any, (number | string)?)
```

Calls `change` with the key's value and sort key (nil if none) and writes what it returns for `seconds`; if another server wrote in between, reads and calls again, so no update is lost. Returning nil leaves it as it is. Returns the new value and sort key.

#### Remove

```luau
SortedMap:Remove(key: string): boolean
```

Takes the key away; whether it was there.

#### GetRange

```luau
SortedMap:GetRange(direction: string, count: number, after: { Key: string, SortKey: (number | string)? }?): { { Key: string, Value: any, SortKey: (number | string)? } }
```

Up to `count` items (at most 200) in order, `"Ascending"` or `"Descending"`, as tables with `Key`, `Value` and `SortKey`. For the next page, pass the last item of this one as `after`.

