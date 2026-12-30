---
description: "Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall."
---

# PlanOpening

```luau
Instance.new("PlanOpening")
```

Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall. A door gets a frame and Leaves (solid with panels, or Glazed), hung on its Hinge side and standing Open into the room; a window gets a frame, glass split into PanesAcross by PanesUp panes and a ledge outside. The inside is the side its wall closes a room on, unless Flip. A Model stretches a model file over the hole instead. Its parts are made again on every device whenever the plan changes and are never saved. A door opens in Play while IsOpen (players use its prompt unless it's IsLocked); scripts set IsOpen or call Toggle, Close, Lock and Unlock, and hear Opened, Closed, StateChanged and Denied, as on a Mechanism.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanOpening.Wall: Instance?
```

The PlanWall it's cut into, in the same FloorPlan. With none, it cuts nothing.

#### Kind

```luau
PlanOpening.Kind: any
```

Door, Window (with a frame, sill and glass) or Opening (a plain hole).

#### Offset

```luau
PlanOpening.Offset: number
```

How far along its wall its middle is, in units from the wall's Start. Kept inside the wall.

#### Width

```luau
PlanOpening.Width: number
```

How wide its hole is, in units.

#### Height

```luau
PlanOpening.Height: number
```

How tall its hole is, in units, up to the top of its wall.

#### Sill

```luau
PlanOpening.Sill: number
```

How far above the floor its hole starts, in units. A door's is 0.

#### Leaves

```luau
PlanOpening.Leaves: number
```

A door's leaves: 0 for an open doorway, 1, or 2 for a pair hung from both sides. A casement window has a pair of sashes when it's 2.

#### Glazed

```luau
PlanOpening.Glazed: boolean
```

Whether a door's leaves have glass in them, split into PanesAcross by PanesUp panes, instead of solid wood with panels.

#### PanesAcross

```luau
PlanOpening.PanesAcross: number
```

How many panes of glass a window (or a glazed door leaf) is split into across, with bars between them.

#### PanesUp

```luau
PlanOpening.PanesUp: number
```

How many panes of glass a window (or a glazed door leaf) is split into up, with bars between them.

#### DoorStyle

```luau
PlanOpening.DoorStyle: any
```

How a door's leaves are made when they aren't Glazed: Shaker (flat panels in a plain frame, the default), Slab (one flush slab), TwoPanel, FourPanel or SixPanel (raised panels with bevelled edges), Craftsman (panes of glass over a dentil shelf and tall flat panels), Plank (boards ledged and braced inside) or Dutch (split across over its handle, glass in its top half and a shelf on its bottom half).

#### Grille

```luau
PlanOpening.Grille: any
```

How a window's or a door's glass is divided: Grid (PanesAcross by PanesUp panes with wooden bars, the default), Prairie (a narrow margin of panes round one large pane), Diamond (wooden bars crossing in diamonds), Leaded (small clear diamonds held in lead) or Stained (coloured glass held in lead, in its StainedPattern). Diamond and Leaded take PanesAcross and PanesUp as the diamonds across and up when either is over 1.

#### StainedPattern

```luau
PlanOpening.StainedPattern: any
```

A Stained grille's pattern: Border (ruby and blue strips with amber corners round pale glass), Lozenge (an amber diamond ringed in ruby among pale diamonds, blue at the edges) or Sunrise (a gold half sun at its foot, its rays fanning out to a blue sky).

#### Hinge

```luau
PlanOpening.Hinge: any
```

Which side a single door leaf or casement sash hangs on, seen from outside (the side it opens away from): Left or Right.

#### Open

```luau
PlanOpening.Open: number
```

Degrees a hinged door's leaves stand open, swung into the room, while it's shut (ajar): from 0 to 120. IsOpen swings them to SwingAngle. A casement or awning window's sashes stand open this far, swung out (up to 90).

#### Operation

```luau
PlanOpening.Operation: any
```

How a door opens (`PlanDoorOperation`): Hinged (the default) swings its leaves into the room; Sliding slides them along the wall's inside face, a pair's right leaf over its left like a patio door; RollUp rolls one curtain up into a box over the head; Sectional (the Garage Door preset's) lifts hinged steel sections up tracks beside the doorway, round a curve over its head and back level under the ceiling, as most garage doors do (GarageStyle, GarageWindows).

#### GarageStyle

```luau
PlanOpening.GarageStyle: any
```

A Sectional door's panels (`PlanGarageStyle`): ShortPanel (a row of short raised panels across each section, the default), LongPanel (long raised panels, about twice as wide) or Flush (flat sections with a fine groove along each).

#### GarageWindows

```luau
PlanOpening.GarageWindows: boolean
```

Whether a Sectional door's top section is a row of windows, one to each of its panels (a short panel's place on a Flush door). Off by default.

#### IsOpen

```luau
PlanOpening.IsOpen: boolean
```

Whether a door, or a window that opens (any WindowType but Fixed), is open. In Play it moves there over about a second on every device; set it from a server Script to open or close it for everyone. Players' prompts toggle it unless it IsLocked.

#### SwingAngle

```luau
PlanOpening.SwingAngle: number
```

Degrees a hinged door's leaves swing to when IsOpen, into the room: from 0 to 120 (90 by default). A casement window's sashes swing out this far (up to 90), an awning window's up to 45.

#### IsLocked

```luau
PlanOpening.IsLocked: boolean
```

A locked door's prompt says Locked and doesn't open or close it (a player trying fires Denied). Scripts can still set IsOpen.

#### KeyItem

```luau
PlanOpening.KeyItem: string
```

The name of the item (or Tool) that unlocks a locked door: its prompt then says Unlock, and a player holding one unlocks and opens the door with it. "" for none.

#### Interactive

```luau
PlanOpening.Interactive: boolean
```

Whether players get a prompt in Play to open and close the door or window (true by default). Turn it off for ones only scripts move. The prompt's look comes from the game's PromptStyle.

#### Opens

```luau
PlanOpening.Opens: any
```

How an Interactive door or window opens for players: "WhenUsed" (the default) with its prompt, or "WhenNear" by itself as a player's character comes within 8 units of it, closing a second after the last one leaves. A WhenNear one has no prompt; a locked one opens only for a player near it holding its KeyItem.

#### Flip

```luau
PlanOpening.Flip: boolean
```

Swaps its inside and outside: which way a door opens and which side a window's ledge is on. The inside is otherwise the side its wall closes a room on.

#### LeafColor

```luau
PlanOpening.LeafColor: Color
```

The color of a door's leaves.

#### HandleModel

```luau
PlanOpening.HandleModel: string
```

A model file in the project used as a door leaf's handle, one on each face at the lock side, its spindle at its origin, in place of the built-in lever. A file with `Right` and `Left` objects (seen from the front, the side its lever points to) is turned so each face's lever points to the hinges; any other file is used whole. Empty (the default) for the built-in lever.

#### DeadboltModel

```luau
PlanOpening.DeadboltModel: string
```

A model file in the project put 0.45 units over each leaf's handle, at its spindle: its `Outside` object on the outside face and its `Inside` object on the inside face, or the whole file on both. Empty (the default) for none.

#### KickplateModel

```luau
PlanOpening.KickplateModel: string
```

A model file in the project stretched across the foot of each leaf's outside face, 0.12 units in from its edges and 0.03 above its foot, as tall as the model (at most a quarter of the leaf). Its `Kickplate` object is used if it has one. Empty (the default) for none.

#### PorchLight

```luau
PlanOpening.PorchLight: any
```

A light beside a door in an outside wall (`PlanPorchLight`), its top just under the door's top, that really shines (free PointLights or SpotLights named PorchLight, made with the door): None (the default), Lantern (a coach lantern hung off the wall on a plate and arm, 42 cm tall, on the side the door opens from, a clear bulb with a glowing filament inside its glass), Lanterns (one either side), Cylinder (a 28 cm up-and-down cylinder washing the wall with two soft beams) or Cylinders. The lights are warm white and cast shadows, so they don't shine into the house, and are on from dusk to dawn (while Lighting's sun stands under about 5°) and off by day. A light that would run off the wall or into another opening is left out.

#### Doorbell

```luau
PlanOpening.Doorbell: any
```

A doorbell beside a door's casing on the side it opens from, 1.22 m (48 in) up (`PlanDoorbell`): None (the default), Button (a narrow plate with a lit push button) or Video (a video doorbell, its camera over its button).

#### HouseNumber

```luau
PlanOpening.HouseNumber: string
```

The house number put up beside a door, on the side away from its doorbell, in figures 12.7 cm (5 in) tall cut from flat metal and standing off the wall, painted FixtureColor. Its figures are drawn and anything else leaves a gap; up to 8 characters. Empty (the default) for none.

#### Mailbox

```luau
PlanOpening.Mailbox: boolean
```

A wall mailbox beside a door, under its house number: a box 38 cm wide with a steeply sloping lid on a hinge along the wall and two newspaper hooks, painted FixtureColor. False by default.

#### FixtureColor

```luau
PlanOpening.FixtureColor: Color
```

The paint of a door's porch lights, house number and mailbox. Near black by default.

#### Stoop

```luau
PlanOpening.Stoop: boolean
```

If true, a door in an outside wall whose floor stands over the ground outside steps down onto a landing at its foot, 3.5 cm under its threshold, 1.05 m deep and 31 cm wider than its casing on each side, with steps of equal height (19 cm at most, 28 cm treads) down its front to the ground, all of it reaching down into the ground. It's the plinth's material, else the foundation's, else concrete. A door onto a porch's floor, within 5 cm of the ground or more than 1.75 m over it has none. False by default; doors placed with the Floor Plan tools have one.

#### WindowType

```luau
PlanOpening.WindowType: any
```

How a window opens (`PlanWindowType`): Fixed (the default, glass in the frame), Casement (sashes hinged at their sides swinging out: one on its Hinge side, or a pair when Leaves is 2), Awning (one sash hinged at its top), DoubleHung (two sashes one over the other) or Sliding (two side by side). The panes split each sash's glass. Open stands a casement's or awning's sashes open, up to 90 degrees. Every kind but Fixed opens and closes in Play (IsOpen): casements and awnings swing out to SwingAngle, a double-hung window slides its lower sash up and a sliding one slides its inside sash across. Arched-top, Circle and Free windows keep fixed glass.

#### Glass

```luau
PlanOpening.Glass: any
```

The glass in a window or a glazed door (`PlanGlass`): Clear (the default), Tinted (dark) or Frosted (milky: light through, no view).

#### Stool

```luau
PlanOpening.Stool: boolean
```

If true (the default), a window more than 1 unit off the floor has a stool (its inside sill) standing out past the frame, with an apron under it.

#### Dressing

```luau
PlanOpening.Dressing: any
```

What hangs inside a window (`PlanWindowDressing`), 5 to 8 cm behind the glass with a pale lining toward the street: None (the default), Curtains (one each side in soft folds, full height, a quarter to a third of the window each, sometimes nearly closed, on a thin rod), Blinds (a roller blind a quarter to three quarters of the way down) or Mixed (each window curtains, a thin sheer, a blind, curtains and a blind, or nothing). The cloth lets some light through. How far each window's are drawn and its cloth's shade differ a little from window to window, the same each time the house is made; far off each is one flat piece, not drawn past 120 m. Windows placed with the Floor Plan tools in an outside wall are Mixed.

#### DressingColor

```luau
PlanOpening.DressingColor: Color
```

The cloth of a window's curtains or blind, each window a shade off it. A white linen by default.

#### Shutters

```luau
PlanOpening.Shutters: string
```

A model file in the project hung on each side of a window, outside, as tall as the window and half as wide, 0.04 units off its edge and just off the wall's face: the model's `Left` and `Right` objects (as seen from the front) if it has them, else the whole file on both sides. It faces out along its -Z with its back on +Z and Y up. A shutter that would run off its wall is left off. Empty (the default) for none.

#### ShutterColor

```luau
PlanOpening.ShutterColor: Color
```

The shutters' paint: multiplies the color of their model's `Paint` material, keeping its grain.

#### Model

```luau
PlanOpening.Model: string
```

A model file stretched over the opening (as wide and tall as it, as deep as the wall and frame, its front facing out) instead of the built-in frame, leaves and glass. Empty (the default) builds them from parts.

#### Top

```luau
PlanOpening.Top: any
```

The shape of its top (`PlanOpeningTop`): Flat (the default), Segmental (a shallow arch), Round (a half round over its sides), Pointed (a Gothic arch) or Circle (the whole opening a circle, an oval when it isn't square; a door takes it as Round). An arched window's or door's glass in the arch is fixed; the window under it opens as its WindowType says. A circle window is fixed glass. Free cuts the outline `ShapePoints` draws (a door keeps its box); a free-shaped window is fixed glass.

#### TopRise

```luau
PlanOpening.TopRise: number
```

Units an arched Top rises over the opening's straight sides, up to its Height (a door's to half its Height, a Segmental arch's to half its Width). 0 (the default) is the shape's own: a sixth of the Width for Segmental, half for Round, three quarters for Pointed.

#### ShapePoints

```luau
PlanOpening.ShapePoints: string
```

A Free Top's outline: points round it, split by commas, each `x y bend`. `x` is 0 to 1 across the opening from its Start side, `y` 0 to 1 up it from its sill, and `bend` how far the edge to the next point bows out (its middle off the straight line, over its length; negative bows in, 0.5 is about a half round). Three to 24 points; an outline that crosses itself cuts the opening's box. Example: `"0 0 0, 1 0 0, 1 0.7 0.5, 0 0.7 0"` is a half round over straight sides.

#### HeadStyle

```luau
PlanOpening.HeadStyle: any
```

What crowns it on the outside of its wall (`PlanOpeningHead`). Auto (the default) goes by the wall's outside: a Soldier course on brick, a stone Lintel on stone, nothing on anything else. Soldier is a course of bricks standing on end over it; FlatArch a gauged flat arch, its bricks fanning out from under its middle; Lintel a cast stone block; Keystone a stone lintel with a keystone standing proud at its middle; Crown a cap of trim over it (a frieze under a cornice); Pediment a crown with a low triangle over it; Cap a small one (a flat head board as wide as a door's casing under a small cornice), as over a Colonial door. Brick heads take the wall's own brick and stand flush with it; stone ones stand a little proud. An arched Top takes no head yet. A file saved before heads keeps None.

#### SillStyle

```luau
PlanOpening.SillStyle: any
```

What a window stands on outside (`PlanOpeningSill`). Auto (the default) goes by the wall's outside: a Brick sill on brick (bricks on edge, sloping out), a Stone sill on stone, the wooden Ledge on anything else. Stone is a cast stone sill sloping out with ends that run into the wall past the window's sides. None leaves the frame on the wall. A file saved before sills keeps Ledge.

#### Transom

```luau
PlanOpening.Transom: number
```

How many fixed lights across a door's transom has, in a row over its leaves (0, the default, for none). The transom takes the top 0.75 of the door's Height: its bar, the lights and its head, the leaves shortening under it. Only a hinged or sliding door with a flat Top and leaves of at least 5 under it takes one.

#### Casing

```luau
PlanOpening.Casing: any
```

How a door's casing is shaped on both faces of its wall (`PlanCasing`): Moulded (the default) or Flat, wider plain boards with eased edges, as round a Colonial or farmhouse door.

#### LeafMaterialVariant

```luau
PlanOpening.LeafMaterialVariant: string
```

A material file (as a part's MaterialVariant) a door's leaves are drawn with, as pictured, its grain running up the leaf, instead of LeafColor's paint. The Floor Plan panel's Door row sets it from the material picker. Empty (the default) for none.

#### Canopy

```luau
PlanOpening.Canopy: any
```

What hangs over it outside (`PlanCanopy`): None (the default), Fabric (sloping canvas on a thin steel frame, sagging a little between its rafters, with a hemmed valance hanging from its front bar and arms from the wall up to that bar), Striped (the same in stripes of CanopyColor and CanopyStripeColor), Metal (a standing-seam sheet held up by two tie rods from the wall), Hood (a painted wooden door hood on two curved brackets, its metal cap in CanopyColor) or Chains (a flat metal canopy hung from the wall on two chains). It is as wide as the opening with a little more each side, its top just over the frame or casing (under the wall's top), its back against the wall's outside face over any cladding.

#### CanopyDepth

```luau
PlanOpening.CanopyDepth: number
```

How far its Canopy reaches out from the wall, in units. 0 (the default) takes the style's own: a fabric awning 2.2 over a window and 2.8 over a door, Metal 2.6, Hood 2.0, Chains 3.0.

#### CanopySides

```luau
PlanOpening.CanopySides: boolean
```

If true, a Fabric or Striped awning's ends are closed with cloth from under its slope down to a line from its valance's foot back to its arms' feet on the wall; false (the default) leaves them open, showing the frame's arms.

#### CanopyValance

```luau
PlanOpening.CanopyValance: any
```

How a Fabric or Striped awning's valance (the cloth hanging from its front bar) ends (`PlanValance`): Scalloped (the default; round scallops, one to each stripe of a striped awning) or Straight, each with a hem along its foot.

#### CanopyColor

```luau
PlanOpening.CanopyColor: Color
```

The Canopy's cloth, sheet or slab colour (a hood's metal cap).

#### CanopyStripeColor

```luau
PlanOpening.CanopyStripeColor: Color
```

A Striped awning's other stripes.

### Events

#### Opened

```luau
PlanOpening.Opened: Signal
```

Fires as a door's IsOpen turns on (it starts opening), on the server and on every player's device.

#### Closed

```luau
PlanOpening.Closed: Signal
```

Fires as a door's IsOpen turns off (it starts closing), on the server and on every player's device.

#### StateChanged

```luau
PlanOpening.StateChanged: Signal
```

Fires with what the door became: "Open", "Closed", "Locked" or "Unlocked", on the server and on every player's device.

#### Denied

```luau
PlanOpening.Denied: Signal
```

Fires on the server with the Player and "Locked" when a player tries to open a locked door, such as to play a rattle.

### Functions

#### Close

```luau
PlanOpening:Close(): boolean
```

Scripts only: closes the door, even a locked one. Returns true.

#### Toggle

```luau
PlanOpening:Toggle(): boolean
```

Scripts only: opens the door if it's shut and shuts it if it's open; a locked door stays shut. Returns whether it moved. (To open it, set IsOpen or call Toggle: its Open property is how far it stands ajar.)

#### Lock

```luau
PlanOpening:Lock(): ()
```

Scripts only: turns IsLocked on, so players can't open it. Fires StateChanged with "Locked".

#### Unlock

```luau
PlanOpening:Unlock(): ()
```

Scripts only: turns IsLocked off. Fires StateChanged with "Unlocked".

