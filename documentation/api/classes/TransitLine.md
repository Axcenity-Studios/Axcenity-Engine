---
description: "A metro, train or bus line (transit lines): its name, colour and badge, what runs it and how often, and its stops, the TransitStops inside it in the order it calls at them."
---

# TransitLine

```luau
Instance.new("TransitLine")
```

A metro, train or bus line (transit lines): its name, colour and badge, what runs it and how often, and its stops, the TransitStops inside it in the order it calls at them. Its route runs along the railways joining one stop to the next; on a double track trains keep to their own track each way. It puts up its stations' signs: a pylon naming each station and the lines calling there, and an arrival board over each platform (lines sharing a station share one set). In the editor, the Lines panel makes one: click its stations in the Scene view in order.

It also has every member of [Instance](Instance.md).

### Properties

#### LineName

```luau
TransitLine.LineName: string
```

The name its signs show and its announcements read, such as "Copper Line". Copper Line by default.

#### LineColor

```luau
TransitLine.LineColor: Color
```

Its colour on its badge, signs, maps and route.

#### Mode

```luau
TransitLine.Mode: any
```

What runs it (Enum.TransitMode): Metro (metro cars, doors both sides, room to stand), Train (regional train cars) or Bus. Metro by default.

#### Badge

```luau
TransitLine.Badge: string
```

The letter or number on its round badge, up to 3 characters. C by default.

#### Every

```luau
TransitLine.Every: number
```

Minutes between one train or bus and the next at each stop, 1 to 120. 6 by default.

#### Ends

```luau
TransitLine.Ends: any
```

What its trains do at the last stop (Enum.TransitLineEnds): TurnBack runs back to the first stop, Loop goes on round to the first (its railways must join up in a ring). TurnBack by default.

#### Cars

```luau
TransitLine.Cars: number
```

Cars in each train, 1 to 8. 6 by default.

#### Speed

```luau
TransitLine.Speed: number
```

Its trains' top speed in km/h, 5 to 300; on a railway whose LineSpeed is lower, that. 90 by default.

#### StopTime

```luau
TransitLine.StopTime: number
```

Seconds its doors stay open at each stop, 0 to 600. 20 by default.

