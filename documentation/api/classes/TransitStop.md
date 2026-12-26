---
description: "One stop of the TransitLine it's in, in order among its stops: a station's platform its trains call at."
---

# TransitStop

```luau
Instance.new("TransitStop")
```

One stop of the TransitLine it's in, in order among its stops: a station's platform its trains call at. Its name is its StopName, else its station's.

It also has every member of [Instance](Instance.md).

### Properties

#### StopName

```luau
TransitStop.StopName: string
```

The name its line's signs show and its announcements read. Empty (the default) takes the name of the station it's at, else Stop and its number.

#### Position

```luau
TransitStop.Position: Vector3
```

Where it was put, in units: its line stops at the station platform nearest here, within 25 m of the track.

#### Station

```luau
TransitStop.Station: Instance?
```

The railway whose station it's at (a TerrainPath with a Track surface and platforms). Nil (the default) takes the railway nearest its Position.

