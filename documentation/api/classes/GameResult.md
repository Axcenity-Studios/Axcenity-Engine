---
description: "Inside a Screen: makes it the game's Win or Lose screen."
---

# GameResult

```luau
Instance.new("GameResult")
```

Inside a Screen: makes it the game's Win or Lose screen. The server decides: a player wins when WinWhen says (they knock out the enemies, a Counter's goal is reached by them, or they touch WinPart) and loses when LoseWhen says (their Health runs out, they fall off, or they run out of Lives). The winner sees WinText, everyone else who won, a player who lost LoseText, and they're held still while it shows. Play again (a click, a tap, Enter, or a controller's A or Start) starts the whole game over once the round is over: everything in the Workspace as it started, the enemies fresh, coins back, counts at 0, and every player on a SpawnPoint. Scripts on the server call Win and Lose, and hear Won and Lost.

It also has every member of [Instance](Instance.md).

### Properties

#### WinWhen

```luau
GameResult.WinWhen: any
```

How a player wins: KnockOutEnemies (the first to knock out KnockOuts of the Fighters the computer controls, the enemies), CounterGoal (the player a Counter's goal is reached by), TouchPart (the first whose character touches WinPart) or Never (only a Script's Win).

#### KnockOuts

```luau
GameResult.KnockOuts: number
```

With WinWhen KnockOutEnemies: how many enemies a player has to knock out; 0, all of them (then whoever knocked out the most wins).

#### WinPart

```luau
GameResult.WinPart: Instance?
```

With WinWhen TouchPart: the part a player's character touches to win, such as a finish line.

#### LoseWhen

```luau
GameResult.LoseWhen: any
```

How a player loses: HealthRunsOut (their character's Health reaches 0, by a Damage Zone or a fight; a fall off the world puts them back at their checkpoint instead), Falls (their character falls off the world), LivesRunOut (they're out Lives times, by health or a fall; their Lives stat counts down) or Never (only a Script's Lose).

#### Lives

```luau
GameResult.Lives: number
```

With LoseWhen LivesRunOut: how many times a player can be out before they lose.

#### WinText

```luau
GameResult.WinText: string
```

What the winner sees (the Screen's Label named Result). Everyone else sees who won.

#### LoseText

```luau
GameResult.LoseText: string
```

What a player who lost sees.

#### PlayAgain

```luau
GameResult.PlayAgain: boolean
```

On: the screen has a Play again button (the Button named PlayAgain). Once someone has won or everyone has lost it starts the whole game over; a player who lost while others play on tries again on their own.

#### ButtonText

```luau
GameResult.ButtonText: string
```

The words on its Play again button.

#### Winner

```luau
GameResult.Winner: Instance?
```

Read-only: the Player who won this round, nil until someone has. The server sets it.

#### Round

```luau
GameResult.Round: number
```

Read-only: 1 as the game starts, one more each time Play again starts the game over.

#### IsShowing

```luau
GameResult.IsShowing: boolean
```

Read-only: whether this device's player sees it (they won, lost, or someone else won).

### Events

#### Won

```luau
GameResult.Won: Signal
```

Fires on the server with the Player who won, once the server has decided.

#### Lost

```luau
GameResult.Lost: Signal
```

Fires on the server with a Player who lost.

### Functions

#### Win

```luau
GameResult:Win(player: Player): ()
```

Scripts on the server: `player` wins this round, as reaching the goal does (Won fires).

#### Lose

```luau
GameResult:Lose(player: Player): ()
```

Scripts on the server: `player` loses this round, as running out of Health does (Lost fires).

