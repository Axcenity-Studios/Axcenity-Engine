---
description: "Factions and how they regard each other (feature expansion AE-01.1), from game:GetService(\"FactionService\")."
---

# FactionService

Factions and how they regard each other (feature expansion AE-01.1), from `game:GetService("FactionService")`. The project's `factions` data table has a row per faction and a column per other faction, each `Friendly`, `Neutral` or `Hostile`; a missing cell is Neutral and a faction is Friendly to itself. A model's faction is its `Faction` attribute, else its Player's Team's `Faction`. Both sides have it.

### Functions

#### GetFaction

```luau
FactionService:GetFaction(instance: Instance): string?
```

The faction `instance` is in: its `Faction` attribute, else its Player's Team's `Faction`. nil for none.

#### GetRelation

```luau
FactionService:GetRelation(a: string | Instance, b: string | Instance): string?
```

How faction `a` regards faction `b`: `"Friendly"`, `"Neutral"` or `"Hostile"`. Each is a faction's name or an Instance (its faction); nil when an Instance is in no faction. A change made with SetRelation wins over the table.

#### SetRelation

```luau
FactionService:SetRelation(a: string | Instance, b: string | Instance, relation: string): ()
```

Scripts only. From now on, faction `a` regards `b` as `relation` (`"Friendly"`, `"Neutral"` or `"Hostile"`); `b`'s view of `a` doesn't change. Players' devices see it too.

