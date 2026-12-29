---
description: "One stop of the TransitLine it's in, in order among its stops: a station's platform its trains call at, or a kerb its buses stop at (with its other side Across the road)."
---

# TransitStop

```luau
Instance.new("TransitStop")
```

One stop of the TransitLine it's in, in order among its stops: a station's platform its trains call at, or a kerb its buses stop at (with its other side Across the road). Its name is its StopName, else its station's.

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

The station it's at: a Station, or a railway (a TerrainPath with a Track surface), where it takes that railway's station nearest its Position. Nil (the default) takes the station nearest its Position, within 25 m of the track.

#### Across

```luau
TransitStop.Across: Instance?
```

On a bus line, the stop across the road where buses going the other way call: its other side (each names the other, and it takes this one's name). Nil (the default): buses both ways call here. The Lines panel makes both when you click beside a road.

#### Shelter

```luau
TransitStop.Shelter: boolean
```

On a bus line, whether the stop has a glass shelter with a bench, behind the pavement facing the road. The stop's sign (its pole and flag with its name and the lines calling there) stands either way, where a bus's front door stops. True by default.

