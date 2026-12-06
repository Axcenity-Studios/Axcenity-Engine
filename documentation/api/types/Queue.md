---
description: "Items in the hub's memory handed out in order (higher priority first, then oldest), from HubService:GetQueue, that every server of the game shares."
---

# Queue

Items in the hub's memory handed out in order (higher priority first, then oldest), from `HubService:GetQueue`, that every server of the game shares. A read hides its items from other readers for the queue's hidden time; `Remove` them with the read ID once handled, or they come back. Each item stays for the seconds it was added with (at most 30 days). Each call pauses the script until the hub answers.

### Functions

#### Add

```luau
Queue:Add(value: any, seconds: number, priority: number?): ()
```

Adds `value` (anything `HttpService:JSONEncode` takes, at most 64 KB) for `seconds`, with `priority` (0 unless given; higher goes first).

#### Read

```luau
Queue:Read(count: number, waitSeconds: number?): ({ any }, string?)
```

Takes up to `count` items (at most 100) that aren't hidden, and hides them; returns their values and the read ID, or an empty table and nil. With `waitSeconds`, waits up to that long for an item when there's none.

#### Remove

```luau
Queue:Remove(readId: string): number
```

Removes the items the read `readId` took, if it still holds them (its hidden time isn't over); how many.

