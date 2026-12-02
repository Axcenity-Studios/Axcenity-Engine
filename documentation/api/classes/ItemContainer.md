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

#### SaveWithPlayer

```luau
ItemContainer.SaveWithPlayer: boolean
```

On, and directly in a Player (a Backpack, a Bank), its items are kept with the player's data by UserId (as SaveService:SetPlayerData keeps values) and come back when they join again, before any ItemService change to it. A copy from PlayerSetup has them before PlayerAdded fires. Off: they last only as long as the Player.

#### EquipmentSlots

```luau
ItemContainer.EquipmentSlots: string
```

Comma-separated slot names ("Head,Chest,MainHand,OffHand"): it's equipment, holding one item per slot, each an item whose EquipSlot column names that slot. Items go in with ItemService:Equip, which checks their Requires against its holder (the Model it's in, or its Player's character); while there, their Stat.<name> columns add to the holder's stats and an item with a Tool template is in hand. Empty: not equipment.

#### StartingItems

```luau
ItemContainer.StartingItems: string
```

Its contents when the game starts, comma-separated: "weapons:sword, potions:heal*3". Given on the server if it's empty then (what a player kept with SaveWithPlayer comes back first), and to a copy that comes into the Workspace or a Player later, such as a PlayerSetup Backpack or a chest a Script clones. One emptied later isn't filled again. The records are game state; only this text is saved in the project.

