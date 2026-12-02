---
description: "The gameplay framework's shared calls (feature expansion AE-01.1), from game:GetService(\"GameplayService\")."
---

# GameplayService

The gameplay framework's shared calls (feature expansion AE-01.1), from `game:GetService("GameplayService")`. Both sides have it; a ClientScript reads what its device has.

### Functions

#### Check

```luau
GameplayService:Check(condition: string | {[string]: any}, subject: Instance, other: Instance?): (boolean, string?)
```

Tests a condition and returns `true`, or `false` and why not ("its Mana is 10, below 20"). The condition is JSON text or a table: `all`, `any` and `not` combine; `{tag = "Status"}` holds when the model has that tag or one under it; `{attribute = "Mana", atLeast = 20}` compares an attribute (`atLeast`, `atMost` or `equals`; a missing number counts as 0); `{faction = "Bandits"}` holds when the model is in that faction; `{relation = "Hostile"}` when its faction regards the other's (or `toward`'s) that way; `of = "other"` reads `other` instead of `subject`. A bad condition is an error naming the bad part.

