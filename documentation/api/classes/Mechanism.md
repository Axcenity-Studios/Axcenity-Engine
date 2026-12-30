---
description: "Inside a part or a Model: makes it a working door, drawer, lid, hatch, valve or shutter."
---

# Mechanism

```luau
Instance.new("Mechanism")
```

Inside a part or a Model: makes it a working door, drawer, lid, hatch, valve or shutter. It turns around (Motion Hinge) or slides along (Slide) its Pivot Attachment's X axis by OpenAmount while IsOpen, over OpenTime seconds, from where its parts were placed (closed, unless the editor left it open). IsLocked keeps it as it is (a player holding its KeyItem unlocks it), and one that NeedsPower only moves while IsPowered. With Interactive, players open and close it with its Prompt. The server moves the parts, so every player sees the same; scripts call Open, Close, Toggle, Lock and Unlock and hear Opened, Closed, StateChanged and Denied. Its parts should be Anchored.

It also has every member of [Instance](Instance.md).

### Properties

#### Motion

```luau
Mechanism.Motion: EnumMechanismMotion | "Hinge" | "Slide"
```

Hinge turns the parts around the Pivot's X axis, as a door, lid or valve does; Slide moves them along it, as a drawer or a sliding hatch does.

#### Pivot

```luau
Mechanism.Pivot: Instance?
```

The Attachment it turns around or slides along: on the frame it hangs in, or on its own moving part, such as one at a door's hinge edge with its X axis pointing up. nil: a Hinge turns like a door around the left edge (-X side) of its part (a Model's PrimaryPart), upright, and a Slide moves toward the front (LookVector).

#### OpenAmount

```luau
Mechanism.OpenAmount: number
```

How far it goes when open: degrees for a Hinge (negative turns the other way), units for a Slide (negative slides back).

#### OpenTime

```luau
Mechanism.OpenTime: number
```

Seconds to go all the way open or closed. It eases in and out; 0 jumps there.

#### IsOpen

```luau
Mechanism.IsOpen: boolean
```

Whether it's open or opening. Setting it opens or closes it, as Open and Close do but without checking IsLocked. With it on when the game starts, a closed one swings open.

#### IsLocked

```luau
Mechanism.IsLocked: boolean
```

On, it stays as it is: its prompt says Locked, Open and Toggle return false, and players who try get Denied. A player holding its KeyItem unlocks it with the prompt.

#### NeedsPower

```luau
Mechanism.NeedsPower: boolean
```

On, it only moves while IsPowered is on too, such as a shutter on a switch or a lift gate; players who try without power get Denied with "NoPower".

#### IsPowered

```luau
Mechanism.IsPowered: boolean
```

Whether its power is on, for one that NeedsPower. Turning it off stops it where it is; on again, it carries on.

#### AutoCloseDelay

```luau
Mechanism.AutoCloseDelay: number
```

Seconds after it's fully open before it closes itself, such as a self-closing door. 0 stays open.

#### Interactive

```luau
Mechanism.Interactive: boolean
```

On, players open and close it with its Prompt during Play. Off, only scripts move it.

#### Opens

```luau
Mechanism.Opens: any
```

How an Interactive one opens for players: "WhenUsed" (the default) with its Prompt, or "WhenNear" by itself as a player's character comes within 8 units of a part it moves, closing a second after the last one leaves. A WhenNear one makes no Prompt; a locked one opens only for a player near it holding its KeyItem.

#### Prompt

```luau
Mechanism.Prompt: Instance?
```

The InteractPrompt players use it with. nil: one is made in its part (its Model's PrimaryPart, or first part) when the game starts, saying Open, Close, Locked or Unlock.

#### KeyItem

```luau
Mechanism.KeyItem: string
```

An item name, such as "Cellar Key". While it's locked, a player who holds one (in one of their item containers, or as a Tool of that name) unlocks and opens it with the prompt. Empty: no key unlocks it.

#### Openness

```luau
Mechanism.Openness: number
```

Read-only: how far open it is now, from 0 (closed) to 1 (OpenAmount). The server moves it over OpenTime. Its parts are placed at this much open: 0, closed, unless the editor left it open.

### Events

#### Opened

```luau
Mechanism.Opened: Signal
```

Fires as IsOpen turns on (it starts opening), on the server and on every player's device.

#### Closed

```luau
Mechanism.Closed: Signal
```

Fires as IsOpen turns off (it starts closing), on the server and on every player's device.

#### StateChanged

```luau
Mechanism.StateChanged: Signal
```

Fires with what it became: "Open", "Closed", "Locked" or "Unlocked", on the server and on every player's device.

#### Denied

```luau
Mechanism.Denied: Signal
```

Fires on the server with the Player and why ("Locked" or "NoPower") when a player tries to open or close it and can't, such as to play a rattle.

### Functions

#### Open

```luau
Mechanism:Open(): boolean
```

Scripts only: opens it, unless it's locked or needs power it hasn't got. Returns whether it's opening (true if it already was).

#### Close

```luau
Mechanism:Close(): boolean
```

Scripts only: closes it, unless it needs power it hasn't got (a locked one can still be closed by a script). Returns whether it's closing.

#### Toggle

```luau
Mechanism:Toggle(): boolean
```

Scripts only: opens it if it's closed and closes it if it's open, as a player's prompt does but with no Denied. Returns whether it moved.

#### Lock

```luau
Mechanism:Lock(): ()
```

Scripts only: turns IsLocked on, so it stays as it is. Fires StateChanged with "Locked".

#### Unlock

```luau
Mechanism:Unlock(): ()
```

Scripts only: turns IsLocked off. Fires StateChanged with "Unlocked".

