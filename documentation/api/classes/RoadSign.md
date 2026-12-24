---
description: "A road sign standing where it is (traffic control): plates of thin aluminium with rounded corners and faces of retroreflective sheeting, drawn as the MUTCD's sign book draws each sign in its colours and real wording (a speed, a street or a route number is what you type in Text), bolted to a punched U-channel, a perforated square tube, a round pipe in band clamps or a wooden post, or street name blades in brackets on the post's top."
---

# RoadSign

```luau
Instance.new("RoadSign")
```

A road sign standing where it is (traffic control): plates of thin aluminium with rounded corners and faces of retroreflective sheeting, drawn as the MUTCD's sign book draws each sign in its colours and real wording (a speed, a street or a route number is what you type in Text), bolted to a punched U-channel, a perforated square tube, a round pipe in band clamps or a wooden post, or street name blades in brackets on the post's top. Its box is Position, Orientation and Size: it stands on the box's bottom, its top Size.Y above, its face looking along its front (-Z). Its parts are made again on every device whenever its settings change and are never saved; Bake in the editor keeps them as a model.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
RoadSign.Position: Vector3
```

The middle of its box, in units: the sign stands on the box's bottom (its foot), so with Size.Y 8.3 it's 4.15 above the ground.

#### Orientation

```luau
RoadSign.Orientation: Vector3
```

Its turn (degrees, as any part's); its face looks along its front (-Z turned by it). Keep it upright to stand it on a post.

#### Size

```luau
RoadSign.Size: Vector3
```

X: how big its plates are, 2.18 (the default) being each sign's conventional road size from the sign book (3.27 is half again as big, for an expressway). Y: how high its top stands above its foot, 8.3 by default (7 feet to the bottom of a 30 inch sign). Z isn't used.

#### Sign

```luau
RoadSign.Sign: any
```

Which sign it is (Enum.RoadSignKind): regulatory (Stop, Yield, SpeedLimit, DoNotEnter, OneWay, turn bans, NoParking, RoadClosed, or Regulatory with your own words), warning (Turn, Curve, Chevron, StopAhead, SignalAhead, PedestrianCrossing, SchoolCrossing, RailroadAhead, or Warning), work zone in orange (RoadWorkAhead, Workers, RoadClosedAhead, OneLaneRoadAhead, BePreparedToStop, Detour, or WorkZone), guide (StreetName, Interstate, USRoute, StateRoute, or Guide) and the railroad Crossbuck. Stop by default.

#### Text

```luau
RoadSign.Text: string
```

What a sign that shows something of yours says: the speed (SpeedLimit), the street (StreetName), the route number (Interstate, USRoute, StateRoute) or the lines of a Regulatory, Warning, WorkZone or Guide sign, split with | or a new line. Empty: the sign's usual wording (25 for a speed limit, Main St for a street).

#### CrossStreet

```luau
RoadSign.CrossStreet: string
```

On a StreetName sign: the street on the upper blade, turned a quarter round. Empty: one blade only.

#### Direction

```luau
RoadSign.Direction: any
```

Which way its arrow, curve, chevron or walking figure points (Enum.RoadSignDirection Right or Left). Right by default.

#### Plaque

```luau
RoadSign.Plaque: any
```

A small plate under the sign (Enum.RoadSignPlaque): AllWay (red, under a stop sign), Ahead, or Text (PlaqueText in the sign's own colours). None by default.

#### PlaqueText

```luau
RoadSign.PlaqueText: string
```

What a Text plaque says, split into lines with | or a new line. Empty: 500 FT.

#### Post

```luau
RoadSign.Post: any
```

What holds it up (Enum.RoadSignPost): UChannel (a punched galvanized channel), SquareTube (a perforated tube in a breakaway sleeve), RoundPipe (the plates in band clamps), Wood (a 4x4) or None (just the plates, to hang on something else). UChannel by default.

#### Fluorescent

```luau
RoadSign.Fluorescent: boolean
```

Pedestrian and school signs in fluorescent yellow-green, as signs are made today (true, the default), or in yellow, the older pedestrian sign with its walker on a crosswalk's lines.

#### Reflectivity

```luau
RoadSign.Reflectivity: number
```

How brightly its sheeting shines back at headlights, from 0 (painted) to 1 (the default, sheeting as on real signs); daylight looks the same either way.

#### CanCollide

```luau
RoadSign.CanCollide: boolean
```

Whether bodies bump into its post and plates. True by default.

