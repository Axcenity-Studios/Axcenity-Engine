---
description: "Inside a part: makes it something players collect by walking into it, such as a coin."
---

# Pickup

```luau
Instance.new("Pickup")
```

Inside a part: makes it something players collect by walking into it, such as a coin. The server decides who gets it, so two players can't take one: the first player whose character touches the part gets Amount added to their Stat (a number in their leaderstats, which the leaderboard shows), the part hides, its ParticleEmitters give off a sparkle and Collected fires. With a RespawnTime it comes back after that many seconds. A Counter on a Screen shows the count.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
Pickup.Enabled: boolean
```

Off: walking into its part does nothing.

#### Stat

```luau
Pickup.Stat: string
```

The player stat it adds to: a number of that name in the player's leaderstats folder (made when it's missing, so the leaderboard shows it too), such as "Coins". Read it with `player.leaderstats.Coins.Value`.

#### Amount

```luau
Pickup.Amount: number
```

How much it adds to the stat of the player who collects it.

#### RespawnTime

```luau
Pickup.RespawnTime: number
```

Seconds after it's collected before it comes back. 0: it stays collected until the game starts over.

#### IsCollected

```luau
Pickup.IsCollected: boolean
```

Read-only: true while it's collected (its part is hidden), until it comes back.

### Events

#### Collected

```luau
Pickup.Collected: Signal
```

Fires on the server with the Player who collected it, after their stat went up, such as to play a sound or open a door.

