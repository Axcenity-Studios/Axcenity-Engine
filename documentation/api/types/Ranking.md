---
description: "A number for each key, read back in order, from DatabaseService:GetRanking: leaderboards and high scores."
---

# Ranking

A number for each key, read back in order, from `DatabaseService:GetRanking`: leaderboards and high scores.

### Functions

#### Set

```luau
Ranking:Set(key: string | number, score: number): boolean
```

Sets the key's number (a finite number).

#### Get

```luau
Ranking:Get(key: string | number): number?
```

The key's number, or nil if it isn't in the ranking.

#### Remove

```luau
Ranking:Remove(key: string | number): boolean
```

Takes the key out of the ranking; whether it was in it.

#### GetTop

```luau
Ranking:GetTop(count: number, skip: number?, ascending: boolean?): { { Key: string, Score: number } }
```

The first `count` entries (at most 100), highest first, after skipping `skip`; lowest first when `ascending` is true. Ties go by key. Each is a table with `Key` and `Score`: `for rank, entry in wins:GetTop(10) do`.

