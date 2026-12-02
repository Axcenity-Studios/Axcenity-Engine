---
description: "A side players can be on, in Teams."
---

# Team

```luau
Instance.new("Team")
```

A side players can be on, in Teams. Its players spawn on SpawnPoints of its TeamColor; players joining go on the AutoAssignable team with the fewest players. `GetPlayers` lists them.

It also has every member of [Instance](Instance.md).

### Properties

#### TeamColor

```luau
Team.TeamColor: Color
```

The team's color: its players spawn on SpawnPoints of this TeamColor.

#### AutoAssignable

```luau
Team.AutoAssignable: boolean
```

If true, players joining are put on this team, or on the AutoAssignable team with the fewest players when there are several.

#### Faction

```luau
Team.Faction: string
```

The faction its players' characters are in (a row of the `factions` data table), unless a character's own `Faction` attribute says another. Empty: none. FactionService reads it.

### Functions

#### GetPlayers

```luau
Team:GetPlayers(): {Player}
```

The Players on this team (their Team is it, and Neutral is off).

