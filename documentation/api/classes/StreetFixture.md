---
description: "A street kit piece standing on its own at its real size: a wooden or concrete utility pole, with or without a transformer, or a utility box (a pad-mounted transformer, telecom pedestal, splice box or fiber handhole), a fire hydrant, its blue road marker, a valve lid or a stretch of painted curb, or a bus stop's shelter, sign, arrival sign, pad or litter bin, or a parking lot's wheel stop, cart corral, pay station, EV charger, lot light, speed hump or table, clearance bar or pipe guard, or a railroad crossing's track and panels, flashing-light signal (gate up or down) or relay bungalow (a unit is 0.35 m)."
---

# StreetFixture

```luau
Instance.new("StreetFixture")
```

A street kit piece standing on its own at its real size: a wooden or concrete utility pole, with or without a transformer, or a utility box (a pad-mounted transformer, telecom pedestal, splice box or fiber handhole), a fire hydrant, its blue road marker, a valve lid or a stretch of painted curb, or a bus stop's shelter, sign, arrival sign, pad or litter bin, or a parking lot's wheel stop, cart corral, pay station, EV charger, lot light, speed hump or table, clearance bar or pipe guard, or a railroad crossing's track and panels, flashing-light signal (gate up or down) or relay bungalow (a unit is 0.35 m). Its model fills its own box (Position, Orientation, Size), which the editor's Move, Rotate and Scale handles change. With LinesTo another StreetFixture, its lines hang from its crossarm and racks to the same points on that pole, and follow either pole when it moves. A piece with lamps, such as the lot light, also makes a SpotLight named Light under each. Its parts are made again on every device whenever it or its LinesTo pole changes and are never saved; Bake in the editor keeps them as a Model.

It also has every member of [Instance](Instance.md).

### Properties

#### Piece

```luau
StreetFixture.Piece: string
```

The street kit piece it is, by its name in the kit: the poles "WoodUtilityPole", "WoodUtilityPoleTransformer", "ConcreteUtilityPole" and "ConcreteUtilityPoleTransformer", and the utility boxes "PadMountTransformer", "TelecomPedestal", "SpliceBox" and "FiberHandhole", and "FireHydrant", "HydrantMarker", "ValveLid", "CurbPaintFireLane" and "CurbPaintNoParking", and the bus stop's "BusShelter", "BusStopSign", "ArrivalSign", "BusStopPad" and "LitterBin", and the parking lot's "WheelStop", "CartCorral", "PayStation", "EvCharger", "LotLight", "SpeedHump", "SpeedTable", "ClearanceBar" and "PipeGuard", and the railroad crossing's "RailCrossing", "CrossingSignal", "CrossingSignalGateDown" and "RelayBungalow". A name the kit doesn't have makes nothing and says so in Output.

#### Position

```luau
StreetFixture.Position: Vector3
```

The middle of its box, in units. A new one is a wooden pole's box with the pole's foot at the origin.

#### Orientation

```luau
StreetFixture.Orientation: Vector3
```

How it's turned, in degrees round X, Y and Z, as a part's. A pole's crossarm runs along its X and its lines along its Z.

#### Size

```luau
StreetFixture.Size: Vector3
```

Its box, in units, which its model is stretched to fill. A new one is the piece's real size (a wooden pole is 6.971 by 31.266 by 1.179 units).

#### LinesTo

```luau
StreetFixture.LinesTo: Instance?
```

Another StreetFixture its lines run to: each line from one of its points (Primary1, Neutral, Secondary1, Telecom1…) to the point of the same name on that pole, sagging as real lines do. They're strung again whenever either pole moves, turns or changes. nil strings nothing.

#### CanCollide

```luau
StreetFixture.CanCollide: boolean
```

Whether characters and parts bump into its solid pieces (a pole's shaft). Its lines never collide. true by default.

#### JoinsRun

```luau
StreetFixture.JoinsRun: boolean
```

If false, the road it stands in strings no lines to or from it, so it is left out of the road's run of poles. true by default.

#### RoadSpot

```luau
StreetFixture.RoadSpot: string
```

Where the road it stands in stood it, when it did. The road keeps it; it isn't set by hand. Once a fixture is moved or changed it no longer matches, so it stays where it is when the road changes.

#### LightColor

```luau
StreetFixture.LightColor: Color
```

The color its lights shine and its lamps glow, for a piece that shines one (a streetlight, a parking lot light). Black, the default, keeps the piece's own color; a road sets its separate streetlights' to its StreetLightColor.

