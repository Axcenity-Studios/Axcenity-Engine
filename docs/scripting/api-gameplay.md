# Gameplay framework

Feature expansion AE-01 ([design](../research/feature-expansion/ae-01-gameplay.md)): the shared pieces that abilities, quests, shops, recipes and AI build on. Code: `crates/gameplay/src/condition.rs` (conditions, no Lua in it) and `gameplay_service.rs` (`GameplayService`). Tags, including `HasTagUnder` and `GetTaggedUnder`, are in [api-core.md](api-core.md).

## Conditions

One way to write "may this happen?", as JSON (a data table cell, a string property) or a Lua table:

```json
{ "all": [
  { "tag": "Status.Stunned", "not": true },
  { "attribute": "Mana", "atLeast": 20 },
  { "attribute": "Class", "equals": "Mage", "of": "other" }
] }
```

| Key | Means |
|---|---|
| `all`, `any` | A list of conditions: every one holds, or one of them does. An empty `any` never holds. |
| `not` | One condition that must not hold, or `"not": true` beside a leaf. |
| `tag` | The Model has the tag, or one under it (`Status` is true for `Status.Stunned`). |
| `attribute` with `atLeast`, `atMost` or `equals` | Compares a number, string or boolean attribute. A missing number attribute counts as 0, as Effects count it; a missing one equals `false`. |
| `of` | `"subject"` (the default) or `"other"`: whose tags and attributes a leaf reads. |

Items, factions, stats and quests add leaves in later subphases.

## GameplayService

`game:GetService("GameplayService")`, on both sides. A ClientScript reads what its device has replicated.

- `Check(condition, subject, other?)` returns `true`, or `false` and the first reason it fails in words: "its Mana is 5, below 20", "it has the tag Status.Stunned", "the other hasn't the tag Shop". `condition` is JSON text (parsed once and kept) or a table; `subject` and `other` are Instances, usually Models. A condition that can't be read is an error that names the bad part ("the attribute Mana needs `atLeast`, `atMost` or `equals`").

```lua
local Gameplay = game:GetService("GameplayService")
local ok, why = Gameplay:Check({ attribute = "Mana", atLeast = 20 }, character)
if not ok then print(why) end
```
