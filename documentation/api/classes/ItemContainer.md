---
description: "Holds items as records, not Instances (a player's backpack, a chest): up to Slots records and MaxWeight, of the category Accepts."
---

# ItemContainer

```luau
Instance.new("ItemContainer")
```

Holds items as records, not Instances (a player's backpack, a chest): up to Slots records and MaxWeight, of the category Accepts. Scripts change them with ItemService (Give, Take, Move, Split, Swap); both sides read them with ItemService:GetItems. Save slots keep them with the world.

It also has every member of [Instance](Instance.md).

### Properties

#### Slots

```luau
ItemContainer.Slots: number
```

How many records (slots) it holds; a stack of one item is one record. 0: no limit.

#### MaxWeight

```luau
ItemContainer.MaxWeight: number
```

The most its items may weigh together, from each item's Weight column. 0: no limit.

#### Accepts

```luau
ItemContainer.Accepts: string
```

The item category it takes, and those under it ("Weapon" takes Weapon.Sword), from each item's Category column. Empty: any.

#### Public

```luau
ItemContainer.Public: boolean
```

On, every player's device gets its records, as a chest's, and players may move items in and out of it from within 12 studs. Off, only the player it's under (inside their Player or their character) gets them. A container under ServerStorage or ServerScriptService reaches no device.

