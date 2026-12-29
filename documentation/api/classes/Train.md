---
description: "A train on a railway (a TerrainPath with a Track surface): a regional diesel unit of Cars cars (a cab at each end) at its real size, standing on the track nearest its Position, or on its Railway when that's set."
---

# Train

```luau
Instance.new("Train")
```

A train on a railway (a TerrainPath with a Track surface): a regional diesel unit of Cars cars (a cab at each end) at its real size, standing on the track nearest its Position, or on its Railway when that's set. In a game it sets off in its Direction, speeds up and slows down at a regional train's rate to no more than its Speed (km/h, and the railway's LineSpeed), stops with its middle at each station's platforms (the railway's own and each Station beside it) for StopTime seconds, and at each end of the line waits as long and turns back, for good. Where it is comes from the seconds since it set off (Departed, on the clock every device shares, set as the game starts), so every device shows it in the same place. While editing it stands where it was put. Its cars (MeshParts named Car1, Car2, …, with their doors' leaves, Car1Door, and each cab's lamps, Car1Lamps) are made again whenever its settings or a railway change and are never saved. A player standing in a car rides along; at a station the doors on its platforms' side open, and the leading cab shows white headlights, the last red tail lights.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Train.Position: Vector3
```

Where it was put, in units: it stands on the railway's track nearest here (on a double track, the nearer track), with its middle level with this point, and sets off from here in a game.

#### Speed

```luau
Train.Speed: number
```

Its top speed in km/h, 5 to 300; on a railway whose LineSpeed is lower, that. 100 by default.

#### StopTime

```luau
Train.StopTime: number
```

Seconds it waits at each station, and at each end of the line before it turns back. 30 by default.

#### Direction

```luau
Train.Direction: any
```

Which way it sets off (Enum.TrainDirection): Forward toward the railway's last point, Backward toward its first. Its first car's cab always faces the last point.

#### Stock

```luau
Train.Stock: any
```

What its cars are (Enum.TrainStock): Regional (the default), a diesel unit with two doors a side, or Metro, a 22.6 m metro car with three wide doors a side that slide into its walls.

#### Railway

```luau
Train.Railway: Instance?
```

The TerrainPath it runs on. Nil (the default) takes the railway nearest its Position.

#### Cars

```luau
Train.Cars: number
```

How many cars, 1 to 8: a cab at each end, the cars between without. 2 by default.

#### StartDelay

```luau
Train.StartDelay: number
```

Seconds it waits, standing where it was put, before it sets off. 0 by default.

#### CanCollide

```luau
Train.CanCollide: boolean
```

Whether its cars block characters and parts.

#### Departed

```luau
Train.Departed: number
```

When it set off, in seconds of the clock every device shares (the seconds since 1970): set by the game as it starts, so every device puts it in the same place. 0 while editing. Set it to 0 in a game to send it off again from where it was put.

