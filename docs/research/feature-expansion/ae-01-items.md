# AE-01.2 Items and inventories: design

Feature expansion AE-01.2 ([roadmap](README.md), wave 1, item 5), after the shared foundations of [ae-01-gameplay.md](ae-01-gameplay.md). It follows AE-D2 (approved 2026-12-02): item **definitions** live in typed data tables, item **instances** are server-held records with stable IDs, and Instances exist only for what lies in the world or is in hand. Tools stay as they are.

**State (2026-12-02):** designed; PR 1 built (`core::items`, the `items` kind, saving in slots); PR 2 built (`ItemContainer` with `Slots`, `MaxWeight`, `Accepts`; ItemService's transactions, reads and `Changed`; the ledger); PR 3 built (records to the devices that may see them, `Public`, players' requests as `RequestMove`, `RequestSplit` and `RequestSwap`). PR 4 built (players' containers kept per UserId with `SaveWithPlayer`; PlayerSetup's ItemContainers copied into each joining Player, so a game's `Backpack` is a container it puts there rather than one every game gets). `OpenFor` comes with the UI kit (PR 6); PR 5 built (world items: `Drop`, `Pickup`, the `Pickup` prompt, `RequestDrop`, `RequestPickup`; a world item is a Model holding a Public `WorldItem` container, so replication and slots need nothing new). Touch pickup isn't built (the prompt is). PR 6 built (equipment: `EquipmentSlots`, `Equip`, `Unequip`, `GetEquipped`, `RequestEquip`, `RequestUnequip`, `Requires` against the holder, `Stat.` Add modifiers kept with stats' sources, and Tool items in hand). A Tool in hand comes from a Tool template whose `Item` names the item (in ReplicatedStorage or ServerStorage) rather than a `Tool` prefab column: a runtime has no prefab loader yet, and `Tool.Item` already names items. PR 7 built (`StartingItems`, given on the server after kept items, and `OpenFor`/`CloseFor`, kept in `ItemStore::opened` so `net` and the request checks read it). PR 8 built (Asset Check: a `StartingItems` or `Tool.Item` naming an item no table has). PR 10's sample, docs and benchmark test are built ahead of PR 9 (they don't need the grids): `crates/samples/projects/items` with 9 game tests, and `gameplay` `bench_item_moves` (100 players' Backpacks of 40 records, 17 moves a frame plus the server's script step), which runs on the benchmark PC, not in the cloud; on Paul's PC (Ryzen 9 9950X3D, release, 2026-12-02) a frame takes 0.084 ms median, 0.141 ms p95 and 0.180 ms at most (0.085, 0.141 and 0.196 ms on a second run), against the 0.5 ms budget; 10,138 moves, none refused. PR 9 built (Paul chose the UI drawing them): an `ItemGrid` element drawn by `ui` from the device's own records (`core::items::ItemView`, kept by ItemService on each device), bound by `Container` or the local player's `ContainerName`, with `::slot`, `::count` and `::fill` parts, rarity borders and drag between grids, which fires `ItemDropped` and, with `MovesItems`, sends the request the drop means; an equipment container's grid is the EquipmentPanel (a cell per named slot), so there's no second class. Insert has ItemGrid (UI) and ItemContainer (Gameplay; a Model and StarterPlayer take one). Not built: the `StartingItems` item picker, tooltips from the definition, and splitting a stack by dragging (a script can, with `ItemDropped` and `MovesItems` off). No choice here needs Paul: every default below follows AE-D2 and the brief's rules (server authority, performance as acceptance, no duplication). Anything that would change a game's design is a property with today's behaviour as its default.

## What exists

- Tools and Inventories (Phase 45, `gameplay/src/tool.rs`, `core/src/tool.rs`): a Tool is an Instance carried as a child of an Inventory, with a hotbar, equip, drop and pickup by touch. `Tool.Item` already names a data-table row as `"table:key"`.
- Data tables with kinds (AE-01.1 PR 6, `project::table_kinds`), conditions (`assets::condition`), stats and modifiers (`gameplay::stats`), stable gameplay IDs (`GameplayService:FindById`).
- SaveService: world state in slots (`save::state`, Instances matched by parent, class and name), and per-UserId player data on a server (scalars only).
- Shield's ledger notices currency and item copies after the fact (`docs/architecture/shield.md`, Phase 2c). Real transactions make most of that unnecessary for items.

What's missing: item definitions, records, stacks, slots and weight, containers other than a Tool Inventory, transfer, equipment slots, saving items, and UI for them.

## 1. Item definitions: the `items` table kind

A data table of kind `items` (any name, so a game can split `weapons`, `potions`, `materials`) has a row per item. An item is named as `"table:key"`, as `Tool.Item` already does (`"weapons:sword"`). Columns the kind knows, all optional:

| Column | Type | Means (default) |
|---|---|---|
| `DisplayName` | String | Shown in UI (the key) |
| `Category` | String | A hierarchical tag (`Weapon.Sword`); filters and conditions match under it |
| `Rarity` | Enum or String | Free text the UI kit styles by (`Common`) |
| `MaxStack` | Integer | How many share one stack; 1 is a unique item (1) |
| `Weight` | Number | Per item (0) |
| `Icon` | Asset (texture) | The slot's picture |
| `Durability` | Number | Starting durability; 0: none (0) |
| `EquipSlot` | String | The equipment slot it goes in (`MainHand`, `Head`); empty: not equipment |
| `Tool` | Asset (prefab) | A Tool made when it's in hand or dropped; empty: a plain pickup |
| `Requires` | Condition | Must hold for its holder to equip or use it (none) |
| `Stat.<name>` | Number | While equipped, an Add modifier on the holder's stat `<name>` (AE-01.1 stats) |

Other columns are the item's own values, read with `ItemService:GetDefinition(item)` (a DataService row). `project::table_kinds` gets the `items` kind: `new_table("items")` makes the usual columns, and `check` refuses a `MaxStack` below 1, a negative `Weight`, an `EquipSlot` on a stackable item and a `Stat.` column that isn't a number.

## 2. Records

An item instance is a record, not an Instance:

```rust
pub struct ItemRecord {
    pub id: ItemId,          // u64 from the world's counter, never reused
    pub item: String,        // "table:key"
    pub count: u32,          // 1..=MaxStack
    pub durability: Option<f64>,
    pub attributes: BTreeMap<String, Value>, // per-instance values (a name engraved, a roll)
}
```

- **Where they live:** `core` gets a plain-data `ItemStore` on the `World` (as the `StringTable` and `TerrainData` are): the next ID and each container's records, by container Instance. It's in `core` so that the world's copy (`World::copy_from`, levels), saves and replication all reach it without depending on `gameplay`. `gameplay` owns every change to it; `World` only offers the store.
- **IDs:** a per-world counter (AE-D2), saved with the world. A record keeps its ID through moves, saves and loads. Splitting a stack makes a new ID; merging keeps the target's.
- **Unique vs stackable:** records of one item with equal `durability` and `attributes` stack up to `MaxStack`. A unique item (`MaxStack` 1) is always its own record.

## 3. Containers

A new class **`ItemContainer`**: an Instance that holds records. Properties:

| Property | Means (default) |
|---|---|
| `Slots` | How many records it holds; 0: no limit (20) |
| `MaxWeight` | 0: no limit (0) |
| `Accepts` | A category prefix (hierarchical) it takes, or empty for any (`""`) |
| `EquipmentSlots` | Comma-separated slot names: this is an equipment container, one record per named slot (`""`) |
| `Public` | Every player's device gets its records, as a chest's; off: only its player's (false) |
| `StartingItems` | Edit-time contents, `weapons:sword, potions:heal*3`, given when the game starts and the container is empty (`""`) |

- **A player's items** are in an ItemContainer under the **Player** (`Players.Bob.Backpack`), so they survive respawns. A game that drops them on death does so in a `Died` handler (one `ItemService:MoveAll`). The default character gets a `Backpack` and an `Equipment` (`EquipmentSlots = "Head,Chest,Legs,Feet,MainHand,OffHand"`).
- **A chest** is a Model with an ItemContainer, usually `Public`.
- An ItemContainer that's destroyed takes its records with it (counted by the ledger as destroyed).

## 4. ItemService (Scripts change, both sides read)

`game:GetService("ItemService")`. Every change is a **transaction** on the server: it checks everything first and changes nothing on failure, returning `false, why` ("the Backpack is full", "a sword weighs 4 and only 2 is left").

- `Give(container, item, count?, attributes?) -> (ok, why)`: all or nothing.
- `Take(container, itemOrId, count?) -> (ok, why)`.
- `Move(from, to, id, count?, slot?)`, `MoveAll(from, to)`, `Split(container, id, count)`, `Swap(container, slotA, slotB)`.
- `Equip(from, equipment, id)`, `Unequip(equipment, slot, to)`: checks `EquipSlot` and `Requires`; equipping adds the item's `Stat.` modifiers to the holder and, for a `Tool` item, puts the Tool in hand (an Instance, so everything Phase 45 does keeps working).
- `Drop(container, id, count?, position?)`: a **WorldItem** Instance (a Model with the item's Tool or a plain pickup and an `InteractPrompt`) lies in the world holding the record; `Pickup(worldItem, container)` and touch or the prompt put it back.
- `SetDurability(container, id, value)`, `SetItemAttribute(container, id, name, value)`.
- Read on both sides (a ClientScript reads what its device has): `GetItems(container)` (records as tables), `GetItem(id)`, `Count(container, item)`, `Weight(container)`, `GetDefinition(item)`, and the event `Changed(container)`.

## 5. Moving items from the UI (players' requests)

Dragging an item in the inventory UI is a request from a player's device, like an Ability's `Activate`: a new message `ItemRequest { Move | Split | Equip | Unequip | Drop | Use }`. The server checks the player may use both containers (their own, a `Public` one they're within `ReachDistance` of, or one a Script opened for them with `ItemService:OpenFor(player, container)`), then runs the same transaction. A modified client gets nothing a Script wouldn't give it. `Use` fires `ItemService.Used(player, record)` for the game to handle.

## 6. Network

- Records reach only the devices that may see them: a player's own containers, `Public` ones, and ones opened for them. A new message sends a container's records whole the first time, then changes (added, removed, changed records). Streaming passes them only to players who have the container. One protocol raise.
- A device's copy is read-only; there's no prediction in the first version (the UI waits a round trip, then the change arrives). Prediction like abilities' cooldown can come later if the round trip shows.

## 7. Saving

- World slots save the `ItemStore` with the world state: records by the saved entry number of their container, and the counter.
- On a server, a player's containers under their Player are saved in `players/<UserId>.json` beside their player data and come back when they rejoin; single-player keeps them in slots as world state.
- `world.json` keeps only `StartingItems` (a property); records are game state, never written into the project.

## 8. UI kit

As built (PR 9): one class, `ItemGrid`, drawn by the UI from each device's records; an equipment container's grid is the EquipmentPanel. `docs/ui.md` has the details. The design was: two UI kit components (the themed kit, `docs/ui.md`): **ItemGrid** (a container's slots: icon, count, durability bar, rarity class for the stylesheet, drag between grids sends an `ItemRequest`) and **EquipmentPanel** (named slots). Both bind to a container (`grid.Container = player.Backpack`) and redraw on `Changed`. Tooltips read the definition. Built from the same `ProgressBar`-style kit pieces, so themes apply.

## 9. Editor

- The Data Table tab: New table ▸ Items (the kind's columns).
- Insert ▸ Gameplay ▸ Item Container; `StartingItems` has a picker of the project's items.
- Asset Check: an `items` table's problems (the kind's check), a `StartingItems` or `Tool.Item` naming an item that isn't there.

## Performance

- Records are plain data in a `HashMap` by container: no Instances, so 10,000 items cost no replication or tree work. A transaction is O(the container's slots).
- Replication sends changes only, and only to the players who see the container.
- Acceptance: a benchmark of 100 players × 40 items with 1,000 moves a second on the server stays under 0.5 ms a frame (`gameplay` bench test), and S10k is unchanged. Measured on the benchmark PC (`cargo test --release -p axcenity-gameplay -- --ignored bench_item_moves --nocapture`), with frame times.

## Security and conservation

- Only Scripts change items. A ClientScript's ItemService calls that change something are errors naming Scripts, as `SetRelation` does.
- Every transaction balances: `ItemService` keeps per-item totals of what was given, taken and destroyed, and tests assert that the sum of all records equals given minus taken after random move, split, merge, drop, pickup, equip and save/load sequences (property tests over seeded random sequences).
- Shield's item ledger reads the store's totals instead of searching attributes, when a game uses ItemService.

## Tests

Unit tests per operation; conservation tests (seeded random sequences, thousands of operations); `net` tests that a player sees only their own and `Public` containers, that a forged `ItemRequest` for someone else's container changes nothing, and that two players' items come back after a server restart; save/load round trips; a sample `items` with game tests (pick up, stack, split, equip a sword that raises Strength, drop and pick up, a chest).

## Order of PRs

1. `core::ItemStore`, `ItemRecord`, IDs; the `items` table kind; saving in slots. No Lua.
2. `ItemContainer` and ItemService's transactions (`Give`, `Take`, `Move`, `Split`, `Swap`, `MoveAll`, reads, `Changed`), slots, weight and `Accepts`; conservation tests.
3. Network: records to the devices that may see them, players' requests (built as generic game system requests, `MessageKind::Request`, with ItemService's `RequestMove`, `RequestSplit`, `RequestSwap` and `RequestRefused`; reach is 12 studs).
4. Players' containers saved per UserId (`SaveWithPlayer`) and PlayerSetup containers copied into each Player.
5. Drop and pickup (world items with a `Pickup` prompt).
6. Equipment: slots, `Requires`, `Stat.` modifiers; Tool items in hand. Built: Tool templates are Tools whose `Item` names the item; a player's `RequestMove` can't fill equipment (only `RequestEquip`, which checks `Requires`).
7. `StartingItems` and `OpenFor`/`CloseFor`.
8. Asset Check for the items the world names.
9. UI kit ItemGrid and EquipmentPanel; editor Insert and pickers.
10. The `items` sample with game tests, the benchmark, docs and wiki.
