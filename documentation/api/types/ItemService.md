---
description: "Items as records (feature expansion AE-01.2), from game:GetService(\"ItemService\")."
---

# ItemService

Items as records (feature expansion AE-01.2), from `game:GetService("ItemService")`. An item is a row of an `items` data table, named `"table:key"` (MaxStack, Weight, Category, Durability); ItemContainers hold its records. Scripts change them, each change all or nothing, returning `true` or `false` and why; both sides read them.

### Properties

#### Changed

```luau
ItemService.Changed: Signal
```

Fires on both sides after a container's items change, on a player's device when the server's change arrives: `function(container) ... end`.

#### RequestRefused

```luau
ItemService.RequestRefused: Signal
```

Fires on the server when it turns down a player's request (`RequestMove`, `RequestSplit`, `RequestSwap`): `function(player, why) ... end`.

### Functions

#### Give

```luau
ItemService:Give(container: Instance, item: string, count: number?, attributes: {[string]: any}?): (boolean, string?)
```

Gives `count` (1) of `item` to the container, topping up its stacks first, with the record's own `attributes` (booleans, numbers, strings). Refused when it's full, too heavy or doesn't take the item's category. Scripts only.

#### Take

```luau
ItemService:Take(container: Instance, item: string | number, count: number?): (boolean, string?)
```

Takes `count` of an item (`"table:key"`, 1 by default, from the last stacks first) or of one record (its `Id`; all of it by default). Scripts only.

#### Move

```luau
ItemService:Move(from: Instance, to: Instance, id: number, count: number?): (boolean, string?)
```

Moves `count` of the record `id` (all of it by default) to another container (or the same), stacking where it can; a whole record that doesn't stack keeps its `Id`. Scripts only.

#### MoveAll

```luau
ItemService:MoveAll(from: Instance, to: Instance): (boolean, string?)
```

Moves every record to another container, all or nothing. Scripts only.

#### Split

```luau
ItemService:Split(container: Instance, id: number, count: number): (number?, string?)
```

Splits `count` off a stack into a new record beside it, returning its `Id`, or nil and why. Scripts only.

#### Swap

```luau
ItemService:Swap(container: Instance, a: number, b: number): (boolean, string?)
```

Swaps the records in two slots (from 1). Scripts only.

#### SetDurability

```luau
ItemService:SetDurability(container: Instance, id: number, durability: number?): (boolean, string?)
```

Sets a record's durability (nil: none). Scripts only.

#### SetItemAttribute

```luau
ItemService:SetItemAttribute(container: Instance, id: number, name: string, value: any): (boolean, string?)
```

Sets one of a record's own values (a boolean, number or string; nil removes it). Scripts only.

#### GetItems

```luau
ItemService:GetItems(container: Instance): {{Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}}}
```

The container's records in slot order, each `{Id, Item, Count, Durability, Attributes}`.

#### GetItem

```luau
ItemService:GetItem(id: number): {Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}, Container: Instance}?
```

The record `id`, with its `Container`, or nil.

#### Count

```luau
ItemService:Count(container: Instance, item: string): number
```

How many of `item` the container holds, in every stack.

#### Weight

```luau
ItemService:Weight(container: Instance): number
```

What the container's items weigh together.

#### Drop

```luau
ItemService:Drop(container: Instance, id: number, count: number?, position: Vector3?): (Instance?, string?)
```

Drops `count` (all) of the record `id` into the world at `position` (with none: a little ahead of the character of the Player the container is in), as a world item: a Model in the Workspace with a part, a `Pickup` InteractPrompt and a Public ItemContainer named `WorldItem` holding the record. Returns the Model, or nil and why. The record moves, so nothing is made or lost. Scripts only.

#### Pickup

```luau
ItemService:Pickup(worldItem: Instance, container: Instance): (boolean, string?)
```

Moves everything in the world item (its Model) into the container, all or nothing; the Model goes once it's empty. A player picks one up with its `Pickup` prompt, into the first ItemContainer directly in their Player that takes it. Scripts only.

#### OpenFor

```luau
ItemService:OpenFor(player: Instance, container: Instance): ()
```

Opens the container for the player: its records reach their device and they may use it with requests from anywhere, as their own, until `CloseFor` or it's destroyed (a shop, a bank, a trade). Not for a container in ServerStorage or ServerScriptService. Scripts only.

#### CloseFor

```luau
ItemService:CloseFor(player: Instance, container: Instance): boolean
```

Closes a container `OpenFor` opened for the player; returns whether it was open. Their device's copy empties. Scripts only.

#### Equip

```luau
ItemService:Equip(from: Instance, equipment: Instance, id: number): (boolean, string?)
```

Equips one of the record `id` from `from` into the equipment container's slot its `EquipSlot` names, moving what's in that slot to `from`. The item's `Requires` must hold for the equipment's holder (the Model it's in, or its Player's character). While equipped, its `Stat.<name>` columns add to the holder's stats, and an item with a Tool template (a Tool whose `Item` names it, in ReplicatedStorage or ServerStorage) is in the holder's hand. Scripts only.

#### Unequip

```luau
ItemService:Unequip(equipment: Instance, slot: string, to: Instance): (boolean, string?)
```

Moves the item in the equipment's `slot` to the container `to`, all or nothing. Scripts only.

#### GetEquipped

```luau
ItemService:GetEquipped(equipment: Instance, slot: string): {Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}}?
```

The record in the equipment's `slot`, as `GetItems` gives each, or nil.

#### RequestEquip

```luau
ItemService:RequestEquip(from: Instance, equipment: Instance, id: number): boolean
```

From a ClientScript: asks the server to `Equip` the record `id` from `from` into the equipment, both containers the local player may use. `RequestMove` can't put items into equipment; this is how a player does. Returns whether it asked.

#### RequestUnequip

```luau
ItemService:RequestUnequip(equipment: Instance, slot: string, to: Instance): boolean
```

From a ClientScript: asks the server to `Unequip` the equipment's `slot` into `to`, both containers the local player may use. Returns whether it asked.

#### RequestMove

```luau
ItemService:RequestMove(from: Instance, to: Instance, id: number, count: number?): boolean
```

From a ClientScript: asks the server to move `count` (all) of the record `id` between two containers the local player may use (their own, under their Player or character, or a Public one within 12 studs of their character). The server checks again and runs `Move`; returns whether it asked. A refusal fires `RequestRefused` on the server.

#### RequestSplit

```luau
ItemService:RequestSplit(container: Instance, id: number, count: number): boolean
```

From a ClientScript: asks the server to split `count` off the record `id`, as `Split` does, in a container the local player may use. Returns whether it asked.

#### RequestDrop

```luau
ItemService:RequestDrop(container: Instance, id: number, count: number?): boolean
```

From a ClientScript: asks the server to drop `count` (all) of the record `id` from a container the local player may use, a little ahead of their character. Returns whether it asked.

#### RequestPickup

```luau
ItemService:RequestPickup(worldItem: Instance): boolean
```

From a ClientScript: asks the server to pick up the world item (its Model) into the local player's own containers, as its `Pickup` prompt does. It must be within 12 studs of their character. Returns whether it asked.

#### RequestSwap

```luau
ItemService:RequestSwap(container: Instance, a: number, b: number): boolean
```

From a ClientScript: asks the server to swap two slots (from 1), as `Swap` does, in a container the local player may use. Returns whether it asked.

