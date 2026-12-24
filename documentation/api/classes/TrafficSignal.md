---
description: "A traffic signal standing where it is (traffic control): heads of 12 inch LED lamps in sections with tunnel visors and backplates, on a tapered galvanized mast arm over the road, on an aluminium pedestal, or hung from a span wire between two wooden poles, with a head on the pole too."
---

# TrafficSignal

```luau
Instance.new("TrafficSignal")
```

A traffic signal standing where it is (traffic control): heads of 12 inch LED lamps in sections with tunnel visors and backplates, on a tapered galvanized mast arm over the road, on an aluminium pedestal, or hung from a span wire between two wooden poles, with a head on the pole too. Its lamps light by themselves: green, yellow and red in turn (Mode Cycle, GreenTime, YellowTime and RedTime seconds, its green Offset seconds into a clock every device shares), flashing yellow or red, or dark; in Manual a script sets Light, and in Cycle Light says what it shows. A left turn head shows arrows, or a flashing yellow arrow while the others are green. Position is its pole's foot; its heads face its front (-Z). Its parts are made again on every device whenever what it looks like changes and are never saved; its lamps change without that.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
TrafficSignal.Position: Vector3
```

Its pole's foot on the ground, in units (a span wire's first pole; a pedestal's foot). The pole stands on the curb at the right of the traffic its heads face.

#### Orientation

```luau
TrafficSignal.Orientation: Vector3
```

Its turn (degrees, as any part's): its heads look along its front (-Z turned by it), toward the traffic they serve, and a mast arm or span wire reaches along its +X, over the road. Keep it upright.

#### Mount

```luau
TrafficSignal.Mount: any
```

What holds its heads (Enum.TrafficSignalMount): MastArm (a tapered galvanized pole with an arm Reach units over the road, the heads hung under it), Pedestal (one head on an aluminium post, 10 feet up) or SpanWire (the heads hung from a wire sagging between two wooden poles Reach units apart). MastArm by default.

#### Reach

```luau
TrafficSignal.Reach: number
```

How far its mast arm reaches over the road, or its span wire runs to its second pole, in units. 26 (30 feet) by default.

#### Heads

```luau
TrafficSignal.Heads: number
```

How many three-lamp heads hang over the road, one a lane (12 feet apart), from the arm's end inward or round the span's middle. 2 by default.

#### TurnHead

```luau
TrafficSignal.TurnHead: any
```

A head for the left turn lane, at the arm's end (Enum.TrafficSignalTurnHead): None, Arrows (red, yellow and green arrows, which go with the other heads: for a road whose oncoming traffic stops meanwhile) or FlashingYellowArrow (four arrows: while the others are green its yellow arrow flashes, turn when it's clear). None by default.

#### PoleHead

```luau
TrafficSignal.PoleHead: boolean
```

If true (the default), a head on the pole's side too, its bottom 9 feet up, for whoever stops beside it. A pedestal always has its one head.

#### Clearance

```luau
TrafficSignal.Clearance: number
```

From the road to the bottom of the heads over it, in units. 14.4 (16.5 feet) by default; the arm or wire is as high as that takes.

#### Backplates

```luau
TrafficSignal.Backplates: boolean
```

If true (the default), each head has a black backplate with a retroreflective yellow border round it, so it stands out against the sky.

#### HousingColor

```luau
TrafficSignal.HousingColor: Color
```

The colour of its heads' housings and visors: black by default; federal yellow and dark green are common too.

#### PreemptionDetector

```luau
TrafficSignal.PreemptionDetector: boolean
```

If true, an emergency vehicle preemption detector under the arm near the pole, looking up the road. False by default.

#### StreetName

```luau
TrafficSignal.StreetName: string
```

On a mast arm, a green street name sign (18 in high, white words 10 in tall, 4 to 12 ft long) hung level under the arm by the pole, saying this; the heads move out along the arm past it. Empty (no sign) by default. Signals a road puts up at its junctions name the street they cross.

#### Mode

```luau
TrafficSignal.Mode: any
```

What it does (Enum.TrafficSignalMode): Cycle (green for GreenTime, yellow for YellowTime, red for RedTime, round and round), FlashingYellow or FlashingRed (once a second), Dark (off), or Manual (it shows Light, for a script to change). Cycle by default.

#### Light

```luau
TrafficSignal.Light: any
```

What it shows (Enum.TrafficSignalLight): Green, Yellow, Red, GreenArrow (its turn heads' green arrow, the others red) or YellowArrow (their yellow arrow, the others red). In Manual, set it to change what it shows; in Cycle, the game keeps it saying what it shows, so a script can read it or listen for its change (in the editor it's left as you set it).

#### GreenTime

```luau
TrafficSignal.GreenTime: number
```

Seconds green each cycle. 25 by default.

#### YellowTime

```luau
TrafficSignal.YellowTime: number
```

Seconds yellow each cycle. 4 by default.

#### RedTime

```luau
TrafficSignal.RedTime: number
```

Seconds red each cycle. 31 by default: green and yellow and two seconds, so the cross street goes in between with a second of all red each way.

#### Offset

```luau
TrafficSignal.Offset: number
```

Seconds into the cycle its green begins. Signals keep time by the clock (the time of day), so every signal and every player agree: signals with the same times and Offset change together, and a cross street's is GreenTime + YellowTime + 1 (30 by default). 0 by default.

#### Reflectivity

```luau
TrafficSignal.Reflectivity: number
```

How brightly its backplates' yellow borders shine back at headlights, from 0 to 1 (new sheeting). 1 by default.

#### CanCollide

```luau
TrafficSignal.CanCollide: boolean
```

If true (the default), its pole, arm and heads are solid; its lamps never are.

