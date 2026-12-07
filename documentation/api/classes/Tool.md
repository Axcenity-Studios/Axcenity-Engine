---
description: "Something a character carries: a Model of parts with a Handle."
---

# Tool

```luau
Instance.new("Tool")
```

Something a character carries: a Model of parts with a Handle. Touching a dropped Tool puts it in the character's Inventory, if there's room; equipping it holds its Grip in the right hand (a skinned character's right hand bone, a part named RightHand, or beside the body). Activated fires on the Primary action while it's in hand. Drop with the Drop action (Backspace, or Y) or tool:Drop().

It also has every member of [Instance](Instance.md).

### Properties

#### Handle

```luau
Tool.Handle: Instance?
```

The part held in the hand and touched to pick the Tool up. nil uses its child part named "Handle".

#### Grip

```luau
Tool.Grip: Instance?
```

The Attachment in the Handle that's put in the right hand, turned as the hand is. nil uses the Handle's Attachment named "Grip", else the Handle's middle.

#### RequiresHandle

```luau
Tool.RequiresHandle: boolean
```

If false, a Tool with no Handle can be carried and equipped (by scripts and the hotbar); it's never picked up by touch.

#### CanBeDropped

```luau
Tool.CanBeDropped: boolean
```

If false, the Drop action and tool:Drop() leave it carried.

#### ToolTip

```luau
Tool.ToolTip: string
```

Text the hotbar shows over the bar while it's in hand.

#### TextureId

```luau
Tool.TextureId: string
```

The image in its hotbar slot, such as "assets/textures/sword.png". Empty shows its Name.

#### Item

```luau
Tool.Item: string
```

The data-table row it is, as "table:key" (such as "weapons:sword"), for scripts to read with DataService. Save slots keep it. Empty for none.

#### LagCompensated

```luau
Tool.LagCompensated: boolean
```

If true, the server's `world:Raycast` calls in handlers of a NetworkEvent inside this Tool are lag compensated for the Player who fired it, until the handler first waits (see RaycastParams.CompensateFor).

#### HoldAnimation

```luau
Tool.HoldAnimation: string
```

A clip (`*.anim.json`) the holder plays over its own animation while the Tool is in hand, on the bones HoldBones names: the grip, the wrists and the fingers that hold this Tool. It fades in and out over HoldBlendTime. Empty plays none.

#### HoldBones

```luau
Tool.HoldBones: string
```

The bones HoldAnimation moves: "Arms" (both arms from the shoulders to the fingertips), "UpperBody" (the spine and everything above it, for a stance) or "All".

#### SupportGrip

```luau
Tool.SupportGrip: Instance?
```

The Attachment in the Tool the holder's left hand reaches for (a pistol's support grip, a rifle's handguard), solved after the Tool is in the right hand so the hand is on it as drawn. nil uses an Attachment in the Tool named "SupportGrip"; with none, the left hand is left to the animation.

#### SupportHand

```luau
Tool.SupportHand: number
```

How far the left hand reaches for SupportGrip, 0 to 1; it eases there over HoldBlendTime. Set 0 to take the hand off (to fetch a magazine) and 1 to put it back.

#### SupportGripTurns

```luau
Tool.SupportGripTurns: boolean
```

On, the left hand also turns as SupportGrip is turned from the holder's MeshPart (as a Transform IKControl's end does), so the support palm lies over the firing hand where the Tool says. Off (the default), only the wrist is put on SupportGrip and the hand keeps the turn its animation gives it.

#### HoldBlendTime

```luau
Tool.HoldBlendTime: number
```

Seconds HoldAnimation and the support hand take to ease in and out when the Tool is equipped, put away or SupportHand changes. The fingers take the first 40% of it going in and the last 40% coming out, so they hold the Tool while the arm moves.

### Events

#### Equipped

```luau
Tool.Equipped: Signal
```

Fires when it goes into the hand: Equip, the hotbar, or a save slot loading with it in hand.

#### Unequipped

```luau
Tool.Unequipped: Signal
```

Fires when it leaves the hand: put away, another equipped, dropped or removed.

#### Activated

```luau
Tool.Activated: Signal
```

Fires when the Primary action (the left mouse button, or RT) is pressed while it's in the player character's hand, such as to swing a sword.

```lua
local tool = script.Parent
tool.Activated:Connect(function()
	print("Swing!")
end)
```

#### Deactivated

```luau
Tool.Deactivated: Signal
```

Fires when the Primary action is let go after Activated, or the Tool leaves the hand first.

### Functions

#### ApplyEffect

```luau
Tool:ApplyEffect(effect: Effect, source: Instance?): Effect?
```

Scripts only: puts a copy of the Effect `effect` on this Model and returns it. Applying it again does what its StackPolicy says: by default it adds a stack to the copy already here (up to its MaxStacks) and starts its Duration over. `source` (who or what applied it) becomes the copy's Source. An instant Effect changes at once and returns nil.

#### RemoveEffectsFrom

```luau
Tool:RemoveEffectsFrom(source: Instance): number
```

Scripts only: removes the Effects on this Model whose Source is `source`, taking their changes back at once, and returns how many.

#### GetStatBase

```luau
Tool:GetStatBase(name: string): number
```

The base of the stat `name` (an attribute, or its Health's or character controller's number property, as Effects find it): while lasting Effects modify it, the value it has without them; otherwise its value. `GetAttribute` reads the current value.

#### SetStatBase

```luau
Tool:SetStatBase(name: string, base: number): ()
```

Scripts only: sets the base of the stat `name`. Its current value is worked out again from the lasting Effects on it: (base + Adds) × Multiplies. With none, it's the same as setting the value.

#### Drop

```luau
Tool:Drop(): boolean
```

Takes it out of its Inventory (and the hand) and puts its Handle on the ground in front of the character, in the World. The character picks it up again once it has stepped off it and touches it. Returns false if it's not carried or CanBeDropped is off.

#### GetPivot

```luau
Tool:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the centre of the box around its parts, unturned.

#### PivotTo

```luau
Tool:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

